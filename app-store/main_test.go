package main

import (
	"bytes"
	"crypto/ed25519"
	"encoding/hex"
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"testing"
)

func newTestStore(t *testing.T) (*StoreServer, *httptest.Server) {
	t.Helper()
	srv, err := NewStoreServer(t.TempDir())
	if err != nil {
		t.Fatalf("NewStoreServer: %v", err)
	}
	return srv, httptest.NewServer(srv.Handler())
}

func TestStoreCatalogSearchAndManifestEd25519(t *testing.T) {
	_, ts := newTestStore(t)
	defer ts.Close()

	// Search quran
	resp, err := http.Get(ts.URL + "/api/v1/search?q=quran")
	if err != nil {
		t.Fatalf("search get: %v", err)
	}
	defer resp.Body.Close()
	var sResp Response
	if err := json.NewDecoder(resp.Body).Decode(&sResp); err != nil {
		t.Fatalf("decode: %v", err)
	}
	items := sResp.Data.([]interface{})
	if len(items) == 0 {
		t.Fatalf("expected search results for quran")
	}

	// Verify real Ed25519 signature on manifest using returned public key
	mResp, err := http.Get(ts.URL + "/api/v1/apps/manifest")
	if err != nil {
		t.Fatalf("manifest get: %v", err)
	}
	defer mResp.Body.Close()
	var mWrap struct {
		Status string        `json:"status"`
		Data   StoreManifest `json:"data"`
	}
	if err := json.NewDecoder(mResp.Body).Decode(&mWrap); err != nil {
		t.Fatalf("decode manifest: %v", err)
	}
	pubBytes, err := hex.DecodeString(mWrap.Data.PublicKey)
	if err != nil || len(pubBytes) != ed25519.PublicKeySize {
		t.Fatalf("invalid public key hex")
	}
	appsJSON, _ := json.Marshal(mWrap.Data.Apps)
	if err := verifyEd25519Hex(ed25519.PublicKey(pubBytes), appsJSON, mWrap.Data.Signature); err != nil {
		t.Fatalf("manifest Ed25519 signature failed verification: %v", err)
	}
}

func TestStoreInstallUninstallAndTamperRejection(t *testing.T) {
	srv, ts := newTestStore(t)
	defer ts.Close()

	// Install using {id: ...} alias (Web UI compatibility)
	body, _ := json.Marshal(map[string]string{"id": "8"})
	resp, err := http.Post(ts.URL+"/api/v1/install", "application/json", bytes.NewReader(body))
	if err != nil {
		t.Fatalf("install: %v", err)
	}
	resp.Body.Close()
	if resp.StatusCode != http.StatusOK {
		t.Fatalf("install expected 200, got %d", resp.StatusCode)
	}

	// Uninstall
	uBody, _ := json.Marshal(map[string]string{"app_id": "8"})
	uResp, err := http.Post(ts.URL+"/api/v1/uninstall", "application/json", bytes.NewReader(uBody))
	if err != nil {
		t.Fatalf("uninstall: %v", err)
	}
	uResp.Body.Close()
	if uResp.StatusCode != http.StatusOK {
		t.Fatalf("uninstall expected 200, got %d", uResp.StatusCode)
	}

	// Tamper with app 8's hash -> install MUST fail 422!
	srv.mu.Lock()
	for i := range srv.catalog {
		if srv.catalog[i].ID == "8" {
			srv.catalog[i].Hash = "0000000000000000000000000000000000000000000000000000000000000000"
		}
	}
	srv.mu.Unlock()

	tBody, _ := json.Marshal(map[string]string{"app_id": "8"})
	tResp, err := http.Post(ts.URL+"/api/v1/install", "application/json", bytes.NewReader(tBody))
	if err != nil {
		t.Fatalf("tampered install: %v", err)
	}
	tResp.Body.Close()
	if tResp.StatusCode != http.StatusUnprocessableEntity {
		t.Fatalf("tampered app install expected 422, got %d", tResp.StatusCode)
	}
}

func TestStorePackageParseAndRepoSyncValidation(t *testing.T) {
	_, ts := newTestStore(t)
	defer ts.Close()

	// Violations detected
	pBody, _ := json.Marshal(PackageParseRequest{
		PackageName:  "com.evil.tracker",
		SandboxPerms: []string{"telemetry=enabled", "filesystem=host"},
	})
	pResp, err := http.Post(ts.URL+"/api/v1/packages/parse", "application/json", bytes.NewReader(pBody))
	if err != nil {
		t.Fatalf("parse: %v", err)
	}
	defer pResp.Body.Close()
	var parsed struct {
		Status string               `json:"status"`
		Data   PackageParseResponse `json:"data"`
	}
	_ = json.NewDecoder(pResp.Body).Decode(&parsed)
	if parsed.Data.Valid || len(parsed.Data.Violations) != 2 {
		t.Fatalf("expected 2 violations, got %+v", parsed)
	}

	// Non-HTTPS repo URL rejected
	badRepo, _ := json.Marshal(RepoSyncRequest{RepoURL: "http://evil.example.com/repo"})
	rResp, err := http.Post(ts.URL+"/api/v1/repos/sync", "application/json", bytes.NewReader(badRepo))
	if err != nil {
		t.Fatalf("bad repo: %v", err)
	}
	rResp.Body.Close()
	if rResp.StatusCode != http.StatusBadRequest {
		t.Fatalf("http repo expected 400, got %d", rResp.StatusCode)
	}

	// HTTPS repo URL accepted
	goodRepo, _ := json.Marshal(RepoSyncRequest{RepoURL: "https://repo.halalos.org/stable"})
	gResp, err := http.Post(ts.URL+"/api/v1/repos/sync", "application/json", bytes.NewReader(goodRepo))
	if err != nil {
		t.Fatalf("good repo: %v", err)
	}
	gResp.Body.Close()
	if gResp.StatusCode != http.StatusOK {
		t.Fatalf("https repo expected 200, got %d", gResp.StatusCode)
	}
}

func TestStoreDeveloperSubmitReviewsUpdatesFamilyAndMetrics(t *testing.T) {
	_, ts := newTestStore(t)
	defer ts.Close()

	// Developer submit signed app
	sub, _ := json.Marshal(AppItem{
		Slug: "hadith-companion", Name: "Hadith Companion", Version: "1.0.0",
		Category: "Islamic Suite", Permissions: []string{"local_storage"},
		Hash: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
	})
	sr, _ := http.Post(ts.URL+"/api/v1/developer/submit", "application/json", bytes.NewReader(sub))
	sr.Body.Close()
	if sr.StatusCode != http.StatusCreated {
		t.Fatalf("submit expected 201, got %d", sr.StatusCode)
	}

	// Telemetry app rejected
	badSub, _ := json.Marshal(AppItem{
		Slug: "spy-app", Name: "Spy", Version: "1.0.0",
		Permissions: []string{"telemetry"},
		Hash:        "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
	})
	bsr, _ := http.Post(ts.URL+"/api/v1/developer/submit", "application/json", bytes.NewReader(badSub))
	bsr.Body.Close()
	if bsr.StatusCode != http.StatusUnprocessableEntity {
		t.Fatalf("telemetry submit expected 422, got %d", bsr.StatusCode)
	}

	// Reviews & rating recalculation
	rev, _ := json.Marshal(AppReview{Author: "Omar", Rating: 4, Comment: "Great"})
	rr, _ := http.Post(ts.URL+"/api/v1/apps/hadith-companion/reviews", "application/json", bytes.NewReader(rev))
	rr.Body.Close()
	if rr.StatusCode != http.StatusCreated {
		t.Fatalf("review expected 201, got %d", rr.StatusCode)
	}

	// Update check
	upd, _ := json.Marshal(map[string]map[string]string{"installed": {"quran-kareem": "1.0.0"}})
	ur, err := http.Post(ts.URL+"/api/v1/updates/check", "application/json", bytes.NewReader(upd))
	if err != nil {
		t.Fatalf("updates check: %v", err)
	}
	defer ur.Body.Close()
	var uOut Response
	_ = json.NewDecoder(ur.Body).Decode(&uOut)
	if len(uOut.Data.([]interface{})) != 1 {
		t.Fatalf("expected 1 update available")
	}

	// Family policy blocks install
	pol, _ := json.Marshal(FamilyPolicy{Enabled: true, BlockedSlugs: []string{"liberapay-client"}})
	pr, _ := http.Post(ts.URL+"/api/v1/family/policy", "application/json", bytes.NewReader(pol))
	pr.Body.Close()
	inst, _ := json.Marshal(map[string]string{"app_id": "liberapay-client"})
	ir, _ := http.Post(ts.URL+"/api/v1/install", "application/json", bytes.NewReader(inst))
	ir.Body.Close()
	if ir.StatusCode != http.StatusForbidden {
		t.Fatalf("family policy should return 403, got %d", ir.StatusCode)
	}

	// /metrics
	mr, err := http.Get(ts.URL + "/metrics")
	if err != nil || mr.StatusCode != 200 {
		t.Fatalf("/metrics failed")
	}
	mr.Body.Close()
}
