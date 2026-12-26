package main

import (
	"net/http"
	"net/http/httptest"
	"os"
	"path/filepath"
	"strings"
	"testing"
)

func TestUpdateMutationsRequireAdminToken(t *testing.T) {
	dir := t.TempDir()
	hub, err := NewServicesHub(dir, "all")
	if err != nil {
		t.Fatal(err)
	}
	ts := httptest.NewServer(hub.Handler())
	defer ts.Close()

	body := map[string]string{"version": "6.6.6", "channel": "stable", "sha256": strings.Repeat("a", 64)}
	for _, path := range []string{"publish", "apply", "rollback"} {
		url := ts.URL + "/api/v1/updates/" + path
		if c, _, _ := doReq(t, http.MethodPost, url, body); c != 401 {
			t.Errorf("%s without a token: expected 401, got %d", path, c)
		}
		if c, _, _ := doReqAuth(t, http.MethodPost, url, body, "wrong"); c != 401 {
			t.Errorf("%s with a wrong token: expected 401, got %d", path, c)
		}
	}
	if n := len(hub.updater.state.Releases); n != 1 {
		t.Errorf("rejected publish must not add a release, have %d", n)
	}

	// Reading stays open
	if c, _, _ := doReq(t, http.MethodGet, ts.URL+"/api/v1/updates/manifest", nil); c != 200 {
		t.Errorf("manifest expected 200, got %d", c)
	}

	// The generated token is private to the service user, and survives a restart
	path := filepath.Join(dir, "updater", "admin.token")
	info, err := os.Stat(path)
	if err != nil || info.Mode().Perm() != 0600 {
		t.Fatalf("admin.token must exist with mode 0600: %v %v", info, err)
	}
	raw, _ := os.ReadFile(path)
	again, err := NewServicesHub(dir, "all")
	if err != nil || again.updater.adminToken != strings.TrimSpace(string(raw)) {
		t.Errorf("token must be reused after a restart (err %v)", err)
	}
}

func TestAdminTokenFromEnvironment(t *testing.T) {
	t.Setenv("HALAL_UPDATE_ADMIN_TOKEN", "short")
	if _, err := NewServicesHub(t.TempDir(), "all"); err == nil {
		t.Error("a short configured token must be refused")
	}
	want := strings.Repeat("k", 32)
	t.Setenv("HALAL_UPDATE_ADMIN_TOKEN", want)
	hub, err := NewServicesHub(t.TempDir(), "all")
	if err != nil || hub.updater.adminToken != want {
		t.Errorf("configured token must be used (err %v)", err)
	}
}
