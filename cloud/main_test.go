package main

import (
	"bytes"
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"os"
	"path/filepath"
	"testing"
	"time"
)

func newTestCloud(t *testing.T) (*CloudServer, *httptest.Server) {
	t.Helper()
	srv, err := NewCloudServer(t.TempDir(), []byte("test-secret-key-at-least-32-bytes-long!"))
	if err != nil {
		t.Fatalf("NewCloudServer: %v", err)
	}
	return srv, httptest.NewServer(srv.Handler())
}

func doJSON(t *testing.T, method, url, token string, body interface{}) (int, APIResponse) {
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
		t.Fatalf("http do: %v", err)
	}
	defer resp.Body.Close()
	var out APIResponse
	_ = json.NewDecoder(resp.Body).Decode(&out)
	return resp.StatusCode, out
}

func TestCloudAuthMFAAndSecurity(t *testing.T) {
	srv, ts := newTestCloud(t)
	defer ts.Close()

	code, resp := doJSON(t, http.MethodPost, ts.URL+"/api/v1/auth/register", "", map[string]string{
		"username": "ahmed", "password": "StrongPassword123!",
	})
	if code != http.StatusCreated {
		t.Fatalf("register expected 201, got %d", code)
	}
	token := resp.Data.(map[string]interface{})["token"].(string)

	// Dev backdoor & forged tokens rejected
	if c, _ := doJSON(t, http.MethodGet, ts.URL+"/api/v1/auth/validate", "halal_dev_master_key", nil); c != 401 {
		t.Fatalf("dev key must be rejected, got %d", c)
	}
	expired, _, _ := SignJWT(srv.jwtSecret, "ahmed", time.Now().Add(-48*time.Hour))
	if c, _ := doJSON(t, http.MethodGet, ts.URL+"/api/v1/auth/validate", expired, nil); c != 401 {
		t.Fatalf("expired token must be rejected, got %d", c)
	}

	// Setup & activate real RFC 6238 TOTP MFA
	code, mfaSetup := doJSON(t, http.MethodPost, ts.URL+"/api/v1/auth/mfa/setup", token, nil)
	if code != 200 {
		t.Fatalf("mfa setup failed: %d", code)
	}
	secret := mfaSetup.Data.(map[string]interface{})["secret"].(string)
	totpCode, _ := GenerateTOTP(secret, time.Now().Unix())
	if c, _ := doJSON(t, http.MethodPost, ts.URL+"/api/v1/auth/mfa/verify", token, map[string]string{"code": totpCode}); c != 200 {
		t.Fatalf("mfa verify failed: %d", c)
	}

	// Login without TOTP fails 401; with valid TOTP succeeds 200!
	if c, _ := doJSON(t, http.MethodPost, ts.URL+"/api/v1/auth/login", "", map[string]string{
		"username": "ahmed", "password": "StrongPassword123!",
	}); c != 401 {
		t.Fatalf("login without MFA must fail 401, got %d", c)
	}
	if c, _ := doJSON(t, http.MethodPost, ts.URL+"/api/v1/auth/login", "", map[string]string{
		"username": "ahmed", "password": "StrongPassword123!", "totp_code": totpCode,
	}); c != 200 {
		t.Fatalf("login with valid MFA expected 200, got %d", c)
	}

	// Logout revokes token
	_, _ = doJSON(t, http.MethodPost, ts.URL+"/api/v1/auth/logout", token, nil)
	if c, _ := doJSON(t, http.MethodGet, ts.URL+"/api/v1/auth/validate", token, nil); c != 401 {
		t.Fatalf("revoked token expected 401, got %d", c)
	}
}

func TestCloudSyncMessagingChannelsVersionsAndBackup(t *testing.T) {
	srv, ts := newTestCloud(t)
	defer ts.Close()

	_, r1 := doJSON(t, http.MethodPost, ts.URL+"/api/v1/auth/register", "", map[string]string{"username": "fatima", "password": "Password12345!"})
	tok1 := r1.Data.(map[string]interface{})["token"].(string)
	_, r2 := doJSON(t, http.MethodPost, ts.URL+"/api/v1/auth/register", "", map[string]string{"username": "yusuf", "password": "Password12345!"})
	tok2 := r2.Data.(map[string]interface{})["token"].(string)

	// Push 2 notes + 1 bookmark
	_, _ = doJSON(t, http.MethodPost, ts.URL+"/api/v1/sync/push", tok1, map[string]string{"data_type": "notes", "payload": "ramadan-v1"})
	_, _ = doJSON(t, http.MethodPost, ts.URL+"/api/v1/sync/push", tok1, map[string]string{"data_type": "notes", "payload": "ramadan-v2"})
	_, _ = doJSON(t, http.MethodPost, ts.URL+"/api/v1/sync/push", tok1, map[string]string{"data_type": "bookmarks", "payload": "quran.com"})

	// Version history & selective sync
	_, verResp := doJSON(t, http.MethodGet, ts.URL+"/api/v1/sync/versions?type=notes", tok1, nil)
	if len(verResp.Data.(map[string]interface{})["versions"].([]interface{})) != 2 {
		t.Fatalf("expected 2 note versions")
	}
	_, selResp := doJSON(t, http.MethodPost, ts.URL+"/api/v1/sync/selective", tok1, map[string][]string{"types": {"bookmarks"}})
	if len(selResp.Data.(map[string]interface{})["blocks"].([]interface{})) != 1 {
		t.Fatalf("expected 1 bookmark block")
	}

	// E2E Messaging
	if c, _ := doJSON(t, http.MethodPost, ts.URL+"/api/v1/messages/send", tok1, map[string]string{"to": "yusuf", "ciphertext": "abc", "nonce": "n1"}); c != 201 {
		t.Fatalf("message send expected 201, got %d", c)
	}
	_, inbox := doJSON(t, http.MethodGet, ts.URL+"/api/v1/messages/inbox", tok2, nil)
	if len(inbox.Data.(map[string]interface{})["messages"].([]interface{})) != 1 {
		t.Fatalf("yusuf expected 1 inbox message")
	}

	// Community Channels & Search
	_, chResp := doJSON(t, http.MethodPost, ts.URL+"/api/v1/channels", tok1, map[string]string{"name": "Quran Study", "description": "Weekly tafsir circle"})
	chID := chResp.Data.(map[string]interface{})["id"].(string)
	if c, _ := doJSON(t, http.MethodPost, ts.URL+"/api/v1/channels/post", tok2, map[string]string{"channel_id": chID, "content": "Assalamu alaikum"}); c != 201 {
		t.Fatalf("channel post expected 201, got %d", c)
	}
	_, srch := doJSON(t, http.MethodGet, ts.URL+"/api/v1/search?q=tafsir", tok1, nil)
	if len(srch.Data.(map[string]interface{})["channels"].([]interface{})) != 1 {
		t.Fatalf("search expected 1 channel match")
	}

	// AES-256-GCM Backup, Restore & Tamper Rejection
	_, bakResp := doJSON(t, http.MethodPost, ts.URL+"/api/v1/storage/backup", tok1, nil)
	bakID := bakResp.Data.(map[string]interface{})["backup_id"].(string)
	vPath := bakResp.Data.(map[string]interface{})["vault_path"].(string)
	srv.mu.Lock()
	srv.Blocks = nil
	srv.mu.Unlock()
	if c, _ := doJSON(t, http.MethodPost, ts.URL+"/api/v1/storage/restore", tok1, map[string]string{"backup_id": bakID}); c != 200 || len(srv.Blocks) != 3 {
		t.Fatalf("restore failed: %d count=%d", c, len(srv.Blocks))
	}
	raw, _ := os.ReadFile(vPath)
	raw[len(raw)-1] ^= 0xFF
	_ = os.WriteFile(filepath.Clean(vPath), raw, 0600)
	if c, _ := doJSON(t, http.MethodPost, ts.URL+"/api/v1/storage/restore", tok1, map[string]string{"backup_id": bakID}); c != 422 {
		t.Fatalf("tampered backup must return 422, got %d", c)
	}

	// Prometheus /metrics endpoint
	mResp, err := http.Get(ts.URL + "/metrics")
	if err != nil || mResp.StatusCode != 200 {
		t.Fatalf("/metrics failed")
	}
	mResp.Body.Close()
}

func TestCloudPQCWotsEndpoints(t *testing.T) {
	_, ts := newTestCloud(t)
	defer ts.Close()

	_, r1 := doJSON(t, http.MethodPost, ts.URL+"/api/v1/auth/register", "", map[string]string{"username": "pqcuser", "password": "Password12345!"})
	tok := r1.Data.(map[string]interface{})["token"].(string)

	c, kpResp := doJSON(t, http.MethodPost, ts.URL+"/api/v1/pqc/keygen", tok, nil)
	if c != 200 {
		t.Fatalf("pqc keygen expected 200, got %d", c)
	}
	kpMap := kpResp.Data.(map[string]interface{})
	seed := kpMap["seed_hex"].(string)
	pub := kpMap["public_key_hex"].(string)

	c, sigResp := doJSON(t, http.MethodPost, ts.URL+"/api/v1/pqc/sign", tok, map[string]string{
		"seed_hex": seed, "message": "halal-os-quantum-safe-block",
	})
	if c != 200 {
		t.Fatalf("pqc sign expected 200, got %d", c)
	}
	sigData := sigResp.Data

	// Valid verification -> 200
	if c, _ := doJSON(t, http.MethodPost, ts.URL+"/api/v1/pqc/verify", "", map[string]interface{}{
		"public_key_hex": pub, "message": "halal-os-quantum-safe-block", "signature": sigData,
	}); c != 200 {
		t.Fatalf("pqc verify valid expected 200, got %d", c)
	}

	// Tampered message -> 422
	if c, _ := doJSON(t, http.MethodPost, ts.URL+"/api/v1/pqc/verify", "", map[string]interface{}{
		"public_key_hex": pub, "message": "tampered-message", "signature": sigData,
	}); c != 422 {
		t.Fatalf("pqc verify tampered expected 422, got %d", c)
	}
}
