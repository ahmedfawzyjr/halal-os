package main

import (
	"encoding/json"
	"math"
	"net/http"
	"testing"
	"time"
)

func TestReportsHideOneComputerButCountMany(t *testing.T) {
	srv, ts := newTestStore(t)
	defer ts.Close()
	// 4000 computers, 1000 of them with gimp
	for i := 0; i < 4000; i++ {
		tally := srv.analytics.Collected["gimp"]
		if tally == nil {
			srv.analytics.Collected = map[string]*Tally{"gimp": {}}
			tally = srv.analytics.Collected["gimp"]
		}
		tally.Reports++
		if flip(i < 1000) {
			tally.Yes++
		}
	}
	// The standard error is about 125 computers; 5 of them make a false alarm very rare
	if got := srv.analytics.Collected["gimp"].estimate(); math.Abs(got-1000) > 650 {
		t.Fatalf("estimate %v, want about 1000", got)
	}
}

func TestNothingIsSentWithoutConsent(t *testing.T) {
	collector, cs := newTestStore(t)
	defer cs.Close()
	srv, ts := newTestStore(t)
	defer ts.Close()
	t.Setenv("HALAL_STORE_ANALYTICS_URL", cs.URL+"/api/v1/analytics/reports")
	now := time.Date(2027, 1, 5, 0, 0, 0, 0, time.UTC)
	if err := srv.sendReport(now); err != nil || len(collector.analytics.Collected) != 0 {
		t.Fatalf("sent without consent: %v %v", err, collector.analytics.Collected)
	}
	var shown struct {
		Data struct {
			Agreed bool
			Report map[string]bool
		}
	}
	if code := post(t, ts.URL+"/api/v1/analytics", map[string]bool{"agreed": true}, &shown); code != 200 || !shown.Data.Agreed || len(shown.Data.Report) == 0 {
		t.Fatalf("choice: %d %+v", code, shown)
	}
	for range 2 { // the second is in the same month
		if err := srv.sendReport(now); err != nil {
			t.Fatal(err)
		}
	}
	tally := collector.analytics.Collected["gimp"]
	if tally == nil || tally.Reports != 1 || (tally.Yes == 1) != shown.Data.Report["gimp"] {
		t.Fatalf("the report differs from what was shown: %+v %v", tally, shown.Data.Report["gimp"])
	}
	resp, err := http.Get(cs.URL + "/api/v1/analytics/reports")
	if err != nil {
		t.Fatal(err)
	}
	defer resp.Body.Close()
	var out struct{ Data []struct{ Slug string } }
	if json.NewDecoder(resp.Body).Decode(&out); len(out.Data) != 0 {
		t.Fatalf("an estimate from one report: %v", out.Data)
	}
}

func TestBetaChannel(t *testing.T) {
	srv, ts := newTestStore(t)
	defer ts.Close()
	var out struct{ Data Job }
	if code := post(t, ts.URL+"/api/v1/install", map[string]string{"app_id": "gimp", "channel": "beta"}, &out); code != http.StatusAccepted || out.Data.Action != "beta" {
		t.Fatalf("beta: %d %+v", code, out)
	}
	for deadline := time.Now().Add(5 * time.Second); !installed(srv, "gimp") && time.Now().Before(deadline); time.Sleep(5 * time.Millisecond) {
	}
	if !installed(srv, "gimp") {
		t.Fatal("the test version is not shown as installed")
	}
	if list, err := backportsSource("NAME=x\nVERSION_CODENAME=bookworm\n"); err != nil || list != "deb http://deb.debian.org/debian bookworm-backports main contrib\n" {
		t.Fatalf("%q %v", list, err)
	}
	if _, err := backportsSource("VERSION_CODENAME=\"x y\"\n"); err == nil {
		t.Fatal("a broken release name was accepted")
	}
}

func TestFamilyPolicySurvivesARestart(t *testing.T) {
	srv, ts := newTestStore(t)
	defer ts.Close()
	post(t, ts.URL+"/api/v1/family/policy", FamilyPolicy{Enabled: true, BlockedSlugs: []string{"gimp"}}, nil)
	again, err := NewStoreServer(srv.dataDir)
	if err != nil || !again.familyPolicy.Enabled {
		t.Fatalf("lost: %v %+v", err, again.familyPolicy)
	}
}
