package main

import (
	"crypto/rand"
	"encoding/binary"
	"encoding/json"
	"math"
	"net/http"
	"os"
	"path/filepath"
	"strconv"
	"sync"
)

type TelemetryService struct {
	mu      sync.RWMutex
	dataDir string
	consent map[string]bool
	buckets map[string]int64
}

var allowedTelemetryBuckets = map[string]bool{
	"os_boot":          true,
	"app_install":      true,
	"prayer_widget":    true,
	"security_alert":   true,
	"offline_ai_query": true,
	"cloud_sync":       true,
}

func NewTelemetryService(dataDir string) (*TelemetryService, error) {
	if err := os.MkdirAll(dataDir, 0700); err != nil {
		return nil, err
	}
	t := &TelemetryService{
		dataDir: dataDir,
		consent: make(map[string]bool),
		buckets: make(map[string]int64),
	}
	t.load()
	return t, nil
}

func (t *TelemetryService) filePath() string { return filepath.Join(t.dataDir, "telemetry.json") }

func (t *TelemetryService) load() {
	if raw, err := os.ReadFile(t.filePath()); err == nil {
		var saved struct {
			Consent map[string]bool  `json:"consent"`
			Buckets map[string]int64 `json:"buckets"`
		}
		if json.Unmarshal(raw, &saved) == nil {
			if saved.Consent != nil {
				t.consent = saved.Consent
			}
			if saved.Buckets != nil {
				t.buckets = saved.Buckets
			}
		}
	}
}

func (t *TelemetryService) save() {
	data, _ := json.MarshalIndent(map[string]interface{}{"consent": t.consent, "buckets": t.buckets}, "", "  ")
	_ = os.WriteFile(t.filePath(), data, 0600)
}

func sampleLaplace(scale float64) float64 {
	var buf [8]byte
	_, _ = rand.Read(buf[:])
	// Map uint64 to (-0.5, 0.5) avoiding exact 0.5
	u := (float64(binary.LittleEndian.Uint64(buf[:])>>11) / (1 << 53)) - 0.5
	if u > 0.4999999 {
		u = 0.4999999
	} else if u < -0.4999999 {
		u = -0.4999999
	}
	if u < 0 {
		return scale * math.Log(1.0+2.0*u)
	}
	return -scale * math.Log(1.0-2.0*u)
}

func (t *TelemetryService) consentHandler(w http.ResponseWriter, r *http.Request) {
	if r.Method != http.MethodPost {
		writeJSON(w, http.StatusMethodNotAllowed, map[string]interface{}{"status": "error", "message": "POST required"})
		return
	}
	var req struct {
		ClientID string `json:"client_id"`
		OptIn    bool   `json:"opt_in"`
	}
	if err := json.NewDecoder(r.Body).Decode(&req); err != nil || req.ClientID == "" {
		writeJSON(w, http.StatusBadRequest, map[string]interface{}{"status": "error", "message": "client_id required"})
		return
	}
	t.mu.Lock()
	t.consent[req.ClientID] = req.OptIn
	t.save()
	t.mu.Unlock()
	writeJSON(w, http.StatusOK, map[string]interface{}{"status": "success", "client_id": req.ClientID, "opt_in": req.OptIn, "default_policy": "opt-out"})
}

func (t *TelemetryService) eventHandler(w http.ResponseWriter, r *http.Request) {
	if r.Method != http.MethodPost {
		writeJSON(w, http.StatusMethodNotAllowed, map[string]interface{}{"status": "error", "message": "POST required"})
		return
	}
	var req struct {
		ClientID string `json:"client_id"`
		Category string `json:"category"`
	}
	if err := json.NewDecoder(r.Body).Decode(&req); err != nil || req.ClientID == "" || req.Category == "" {
		writeJSON(w, http.StatusBadRequest, map[string]interface{}{"status": "error", "message": "client_id and category required"})
		return
	}
	t.mu.Lock()
	if !t.consent[req.ClientID] {
		t.mu.Unlock()
		writeJSON(w, http.StatusForbidden, map[string]interface{}{"status": "denied", "message": "Telemetry disabled by default; explicit opt-in required"})
		return
	}
	if !allowedTelemetryBuckets[req.Category] {
		t.mu.Unlock()
		writeJSON(w, http.StatusBadRequest, map[string]interface{}{"status": "error", "message": "Unknown aggregate bucket category"})
		return
	}
	// Strictly increment only the coarse bucket counter; all extra fields/PII are discarded.
	t.buckets[req.Category]++
	t.save()
	t.mu.Unlock()
	writeJSON(w, http.StatusAccepted, map[string]interface{}{"status": "accepted", "category": req.Category, "pii_stored": false})
}

func (t *TelemetryService) aggregateHandler(w http.ResponseWriter, r *http.Request) {
	eps := 1.0
	if raw := r.URL.Query().Get("epsilon"); raw != "" {
		if parsed, err := strconv.ParseFloat(raw, 64); err == nil && parsed > 0.05 && parsed <= 10.0 {
			eps = parsed
		}
	}
	scale := 1.0 / eps
	t.mu.RLock()
	noisy := make(map[string]float64, len(t.buckets))
	for k, v := range t.buckets {
		val := float64(v) + sampleLaplace(scale)
		if val < 0 {
			val = 0
		}
		noisy[k] = math.Round(val*100) / 100
	}
	t.mu.RUnlock()
	writeJSON(w, http.StatusOK, map[string]interface{}{
		"status":        "success",
		"privacy_model": "epsilon-differential-privacy",
		"epsilon":       eps,
		"pii_stored":    false,
		"aggregates":    noisy,
	})
}
