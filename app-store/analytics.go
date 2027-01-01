package main

import (
	"bytes"
	"crypto/rand"
	"encoding/binary"
	"encoding/json"
	"fmt"
	"math"
	"net/http"
	"os"
	"sort"
	"time"
)

// Private analytics: which apps are in use, without knowing who uses them.
// Each computer flips its own answer with a known probability before it leaves
// (randomised response), so one report proves nothing about its sender, while
// many reports still add up to a good estimate. Off until the person agrees.

// reportEpsilon is the privacy loss of one answer: e^0.5 is about 1.65 to 1.
const reportEpsilon = 0.5

// minReports hides estimates that so few computers could not make meaningful.
const minReports = 50

type Analytics struct {
	Agreed bool `json:"agreed"`
	// Sent holds the month and the flipped answers of the last report. The same
	// answer is repeated while the truth stays the same: averaging many months
	// therefore reveals nothing more.
	Sent    string          `json:"sent,omitempty"`
	Answers map[string]bool `json:"answers,omitempty"`
	Truth   map[string]bool `json:"truth,omitempty"`
	// Collected is filled only on a server that receives reports.
	Collected map[string]*Tally `json:"collected,omitempty"`
}

type Tally struct {
	Reports int `json:"reports"`
	Yes     int `json:"yes"`
}

func truthProbability() float64 { return math.Exp(reportEpsilon) / (1 + math.Exp(reportEpsilon)) }

// flip answers truthfully with truthProbability.
func flip(truth bool) bool {
	var b [8]byte
	if _, err := rand.Read(b[:]); err != nil {
		panic(err)
	}
	if float64(binary.BigEndian.Uint64(b[:])>>11)/(1<<53) < truthProbability() {
		return truth
	}
	return !truth
}

// reportLocked makes the answers of this computer. s.mu must be held.
func (s *StoreServer) reportLocked() map[string]bool {
	a := &s.analytics
	if a.Answers == nil {
		a.Answers, a.Truth = map[string]bool{}, map[string]bool{}
	}
	report := map[string]bool{}
	for _, app := range s.catalog {
		if app.Origin != "" || app.Source.Type == "builtin" {
			continue
		}
		if before, known := a.Truth[app.Slug]; !known || before != app.Installed {
			a.Truth[app.Slug], a.Answers[app.Slug] = app.Installed, flip(app.Installed)
		}
		report[app.Slug] = a.Answers[app.Slug]
	}
	return report
}

// estimate removes the known share of flipped answers.
func (t Tally) estimate() float64 {
	p := truthProbability()
	n := (float64(t.Yes) - float64(t.Reports)*(1-p)) / (2*p - 1)
	return math.Round(math.Max(0, math.Min(float64(t.Reports), n)))
}

// analyticsHandler shows exactly what would be sent, and takes the choice.
func (s *StoreServer) analyticsHandler(w http.ResponseWriter, r *http.Request) {
	s.mu.Lock()
	defer s.mu.Unlock()
	if r.Method == http.MethodPost {
		var choice struct {
			Agreed bool `json:"agreed"`
		}
		if json.NewDecoder(r.Body).Decode(&choice) != nil {
			w.WriteHeader(http.StatusBadRequest)
			return
		}
		s.analytics.Agreed = choice.Agreed
	}
	report := s.reportLocked()
	if err := s.saveJSON("analytics.json", s.analytics); err != nil {
		w.WriteHeader(http.StatusInternalServerError)
		_ = json.NewEncoder(w).Encode(Response{Status: "Error", Message: "The choice could not be saved"})
		return
	}
	_ = json.NewEncoder(w).Encode(Response{Status: "Success", Message: "What a report would say", Data: map[string]interface{}{
		"agreed": s.analytics.Agreed, "server": os.Getenv("HALAL_STORE_ANALYTICS_URL"), "last_sent": s.analytics.Sent,
		"truth_probability": truthProbability(), "report": report,
	}})
}

// analyticsReportsHandler receives reports and gives estimates of how many use each app.
func (s *StoreServer) analyticsReportsHandler(w http.ResponseWriter, r *http.Request) {
	s.mu.Lock()
	defer s.mu.Unlock()
	if r.Method == http.MethodPost {
		var report map[string]bool
		if json.NewDecoder(http.MaxBytesReader(w, r.Body, 64<<10)).Decode(&report) != nil {
			w.WriteHeader(http.StatusBadRequest)
			return
		}
		if s.analytics.Collected == nil {
			s.analytics.Collected = map[string]*Tally{}
		}
		for _, app := range s.catalog {
			if answer, ok := report[app.Slug]; ok {
				t := s.analytics.Collected[app.Slug]
				if t == nil {
					t = &Tally{}
					s.analytics.Collected[app.Slug] = t
				}
				t.Reports++
				if answer {
					t.Yes++
				}
			}
		}
		if err := s.saveJSON("analytics.json", s.analytics); err != nil {
			w.WriteHeader(http.StatusInternalServerError)
			return
		}
		w.WriteHeader(http.StatusNoContent)
		return
	}
	type row struct {
		Slug      string  `json:"slug"`
		Reports   int     `json:"reports"`
		Estimated float64 `json:"estimated_installs"`
	}
	rows := []row{}
	for slug, t := range s.analytics.Collected {
		if t.Reports >= minReports {
			rows = append(rows, row{slug, t.Reports, t.estimate()})
		}
	}
	sort.Slice(rows, func(i, j int) bool { return rows[i].Slug < rows[j].Slug })
	_ = json.NewEncoder(w).Encode(Response{Status: "Success", Message: fmt.Sprintf("Estimates from at least %d reports", minReports), Data: rows})
}

// sendReport sends one report a month, if the person agreed and a server is set.
func (s *StoreServer) sendReport(now time.Time) error {
	server := os.Getenv("HALAL_STORE_ANALYTICS_URL")
	month := now.UTC().Format("2006-01")
	s.mu.Lock()
	if server == "" || !s.analytics.Agreed || s.analytics.Sent == month {
		s.mu.Unlock()
		return nil
	}
	body, err := json.Marshal(s.reportLocked())
	if err == nil {
		err = s.saveJSON("analytics.json", s.analytics)
	}
	s.mu.Unlock()
	if err != nil {
		return err
	}
	client := http.Client{Timeout: 20 * time.Second}
	resp, err := client.Post(server, "application/json", bytes.NewReader(body))
	if err != nil {
		return err
	}
	defer resp.Body.Close()
	if resp.StatusCode >= 300 {
		return fmt.Errorf("the analytics server answered %s", resp.Status)
	}
	s.mu.Lock()
	defer s.mu.Unlock()
	s.analytics.Sent = month
	return s.saveJSON("analytics.json", s.analytics)
}

func (s *StoreServer) sendReports() {
	for ; ; time.Sleep(6 * time.Hour) {
		if err := s.sendReport(time.Now()); err != nil {
			fmt.Fprintln(os.Stderr, "analytics:", err)
		}
	}
}
