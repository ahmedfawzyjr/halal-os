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
	srv.installer = &fakeInstaller{versions: map[string]string{}}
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
	upd, _ := json.Marshal(map[string]map[string]string{"installed": {"hadith-companion": "0.9.0"}})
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
	pol, _ := json.Marshal(FamilyPolicy{Enabled: true, BlockedSlugs: []string{"gimp"}})
	pr, _ := http.Post(ts.URL+"/api/v1/family/policy", "application/json", bytes.NewReader(pol))
	pr.Body.Close()
	inst, _ := json.Marshal(map[string]string{"app_id": "gimp"})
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
