package main

import (
	"bytes"
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"io"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"
)

func doReq(t *testing.T, method, url string, body interface{}) (int, map[string]interface{}, string) {
	t.Helper()
	return doReqAuth(t, method, url, body, "")
}

func doReqAuth(t *testing.T, method, url string, body interface{}, token string) (int, map[string]interface{}, string) {
	t.Helper()
	var buf bytes.Buffer
	if body != nil {
		_ = json.NewEncoder(&buf).Encode(body)
	}
	req, _ := http.NewRequest(method, url, &buf)
	req.Header.Set("Content-Type", "application/json")
	if token != "" {
		req.Header.Set("Authorization", "Bearer "+token)
	}
	resp, err := http.DefaultClient.Do(req)
	if err != nil {
		t.Fatalf("http %s %s: %v", method, url, err)
	}
	defer resp.Body.Close()
	raw, _ := io.ReadAll(resp.Body)
	var m map[string]interface{}
	_ = json.Unmarshal(raw, &m)
	return resp.StatusCode, m, string(raw)
}

func TestUpdaterPublishApplyTamperAndRollback(t *testing.T) {
	hub, err := NewServicesHub(t.TempDir(), "all")
	if err != nil {
		t.Fatalf("NewServicesHub: %v", err)
	}
	ts := httptest.NewServer(hub.Handler())
	defer ts.Close()

	sum := sha256.Sum256([]byte("halal-os-2.1.0-release-image"))
	c, pubResp, _ := doReqAuth(t, http.MethodPost, ts.URL+"/api/v1/updates/publish", map[string]string{
		"version": "2.1.0", "channel": "stable", "sha256": hex.EncodeToString(sum[:]), "notes": "Wave 3 release",
	}, hub.updater.adminToken)
	if c != 201 {
		t.Fatalf("publish expected 201, got %d", c)
	}
	rel := pubResp["release"].(map[string]interface{})

	// Tampered SHA-256 rejected with 422
	badRel := map[string]interface{}{}
	for k, v := range rel {
		badRel[k] = v
	}
	badRel["version"] = "9.9.9-evil"
	if c, _, _ := doReqAuth(t, http.MethodPost, ts.URL+"/api/v1/updates/apply", badRel, hub.updater.adminToken); c != 422 {
		t.Fatalf("tampered release must be rejected 422, got %d", c)
	}

	// Authentic release applies atomically
	c, appResp, _ := doReqAuth(t, http.MethodPost, ts.URL+"/api/v1/updates/apply", rel, hub.updater.adminToken)
	if c != 200 || appResp["current_version"] != "2.1.0" || appResp["previous_version"] != "2.0.0" {
		t.Fatalf("apply failed: %d %v", c, appResp)
	}

	// Atomic rollback restores 2.0.0
	c, rbResp, _ := doReqAuth(t, http.MethodPost, ts.URL+"/api/v1/updates/rollback", map[string]string{}, hub.updater.adminToken)
	if c != 200 || rbResp["current_version"] != "2.0.0" {
		t.Fatalf("rollback failed: %d %v", c, rbResp)
	}
}

func TestNotificationsAndTelemetryAndAIGateway(t *testing.T) {
	mockAmina := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		writeJSON(w, http.StatusOK, map[string]interface{}{"response": "Wa alaykum assalam from mock Amina", "action": "CHAT"})
	}))
	defer mockAmina.Close()

	hub, err := NewServicesHub(t.TempDir(), "all")
	if err != nil {
		t.Fatalf("NewServicesHub: %v", err)
	}
	hub.aiGateway.aminaURL = mockAmina.URL
	ts := httptest.NewServer(hub.Handler())
	defer ts.Close()

	// Notifications send, list, ack & SSE once
	c, nResp, _ := doReq(t, http.MethodPost, ts.URL+"/api/v1/notifications/send", map[string]string{
		"recipient": "ahmed", "category": "adhan", "title": "Fajr Adhan", "body": "05:15 AM", "priority": "high",
	})
	if c != 201 {
		t.Fatalf("notify send expected 201, got %d", c)
	}
	id := int(nResp["notification"].(map[string]interface{})["id"].(float64))
	_, listResp, _ := doReq(t, http.MethodGet, ts.URL+"/api/v1/notifications/list?user=ahmed", nil)
	if int(listResp["count"].(float64)) != 1 {
		t.Fatalf("expected 1 notification")
	}
	if c, _, _ := doReq(t, http.MethodPost, ts.URL+"/api/v1/notifications/ack", map[string]int{"id": id}); c != 200 {
		t.Fatalf("ack expected 200, got %d", c)
	}
	_, _, sseRaw := doReq(t, http.MethodGet, ts.URL+"/api/v1/notifications/stream?user=ahmed&once=1", nil)
	if !strings.Contains(sseRaw, "Fajr Adhan") {
		t.Fatalf("expected SSE payload with notification")
	}

	// Telemetry strictly opt-out by default (403)
	if c, _, _ := doReq(t, http.MethodPost, ts.URL+"/api/v1/telemetry/event", map[string]string{"client_id": "dev1", "category": "os_boot"}); c != 403 {
		t.Fatalf("opt-out telemetry must return 403, got %d", c)
	}
	_, _, _ = doReq(t, http.MethodPost, ts.URL+"/api/v1/telemetry/consent", map[string]interface{}{"client_id": "dev1", "opt_in": true})
	if c, _, _ := doReq(t, http.MethodPost, ts.URL+"/api/v1/telemetry/event", map[string]string{"client_id": "dev1", "category": "os_boot"}); c != 202 {
		t.Fatalf("opt-in telemetry expected 202, got %d", c)
	}
	c, agg, _ := doReq(t, http.MethodGet, ts.URL+"/api/v1/telemetry/aggregate?epsilon=1.0", nil)
	if c != 200 || agg["privacy_model"] != "epsilon-differential-privacy" || agg["pii_stored"] != false {
		t.Fatalf("unexpected DP aggregate response: %d %v", c, agg)
	}

	// AI Gateway models & proxy
	if c, _, _ := doReq(t, http.MethodGet, ts.URL+"/api/v1/ai/models", nil); c != 200 {
		t.Fatalf("ai models expected 200, got %d", c)
	}
	c, aiResp, _ := doReq(t, http.MethodPost, ts.URL+"/api/v1/ai/route", map[string]string{"target": "amina-local", "prompt": "salam"})
	if c != 200 || !strings.Contains(aiResp["response"].(string), "mock Amina") {
		t.Fatalf("ai route proxy failed: %d %v", c, aiResp)
	}

	// Rate limit kicks in after burst (20)
	hub.aiGateway.maxTokens = 2
	hub.aiGateway.refillRate = 0
	delete(hub.aiGateway.buckets, "127.0.0.1")
	got429 := false
	for i := 0; i < 6; i++ {
		st, _, _ := doReq(t, http.MethodPost, ts.URL+"/api/v1/ai/route", map[string]string{"target": "amina-local", "prompt": "ping"})
		if st == 429 {
			got429 = true
			break
		}
	}
	if !got429 {
		t.Fatalf("expected HTTP 429 rate limit")
	}

	// Metrics endpoint
	c, _, mText := doReq(t, http.MethodGet, ts.URL+"/metrics", nil)
	if c != 200 || !strings.Contains(mText, "halal_microservices_requests_total") {
		t.Fatalf("metrics check failed: %d", c)
	}
}
