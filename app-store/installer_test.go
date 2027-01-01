package main

import (
	"bytes"
	"context"
	"crypto/ed25519"
	"encoding/hex"
	"encoding/json"
	"errors"
	"net/http"
	"net/http/httptest"
	"reflect"
	"sync"
	"testing"
	"time"
)

type fakeInstaller struct {
	mu       sync.Mutex
	versions map[string]string // package -> version
	fail     error
	noEffect bool
}

func (f *fakeInstaller) Apply(_ context.Context, action, slug string) error {
	f.mu.Lock()
	defer f.mu.Unlock()
	if f.fail != nil || f.noEffect {
		return f.fail
	}
	for _, app := range defaultCatalog() {
		if app.Slug == slug {
			delete(f.versions, app.Source.Package)
			if action == "install" {
				f.versions[app.Source.Package] = "1.2.3"
			}
		}
	}
	return nil
}

func (f *fakeInstaller) Version(src Source) string {
	f.mu.Lock()
	defer f.mu.Unlock()
	return f.versions[src.Package]
}

func post(t *testing.T, url string, body interface{}, out interface{}) int {
	t.Helper()
	raw, _ := json.Marshal(body)
	resp, err := http.Post(url, "application/json", bytes.NewReader(raw))
	if err != nil {
		t.Fatal(err)
	}
	defer resp.Body.Close()
	if out != nil {
		_ = json.NewDecoder(resp.Body).Decode(out)
	}
	return resp.StatusCode
}

func runToEnd(t *testing.T, base, action, app string) Job {
	t.Helper()
	var out struct{ Data Job }
	if code := post(t, base+"/api/v1/"+action, map[string]string{"app_id": app}, &out); code != http.StatusAccepted {
		t.Fatalf("%s %s: got %d", action, app, code)
	}
	for deadline := time.Now().Add(5 * time.Second); time.Now().Before(deadline); time.Sleep(5 * time.Millisecond) {
		resp, err := http.Get(base + "/api/v1/jobs/" + out.Data.ID)
		if err != nil {
			t.Fatal(err)
		}
		_ = json.NewDecoder(resp.Body).Decode(&out)
		resp.Body.Close()
		if out.Data.State != "running" {
			return out.Data
		}
	}
	t.Fatal("job did not finish")
	return Job{}
}

func installed(s *StoreServer, slug string) bool {
	s.mu.RLock()
	defer s.mu.RUnlock()
	for _, app := range s.catalog {
		if app.Slug == slug {
			return app.Installed
		}
	}
	return false
}

func TestInstallAndRemoveFollowThePackageManager(t *testing.T) {
	srv, ts := newTestStore(t)
	defer ts.Close()
	if job := runToEnd(t, ts.URL, "install", "gimp"); job.State != "done" || job.Version != "1.2.3" || !installed(srv, "gimp") {
		t.Fatalf("install: %+v", job)
	}
	if job := runToEnd(t, ts.URL, "uninstall", "gimp"); job.State != "done" || installed(srv, "gimp") {
		t.Fatalf("remove: %+v", job)
	}
}

func TestFailedInstallIsNeverShownAsInstalled(t *testing.T) {
	srv, ts := newTestStore(t)
	defer ts.Close()
	srv.installer = &fakeInstaller{versions: map[string]string{}, fail: errors.New("no network")}
	if job := runToEnd(t, ts.URL, "install", "gimp"); job.State != "failed" || job.Error != "no network" || installed(srv, "gimp") {
		t.Fatalf("failure: %+v", job)
	}
	srv.installer = &fakeInstaller{versions: map[string]string{}, noEffect: true}
	if job := runToEnd(t, ts.URL, "install", "gimp"); job.State != "failed" || installed(srv, "gimp") {
		t.Fatalf("no effect: %+v", job)
	}
}

func TestBuiltinAndUnsourcedAppsCannotBeInstalled(t *testing.T) {
	_, ts := newTestStore(t)
	defer ts.Close()
	sub := AppItem{Slug: "my-app", Name: "Mine", Version: "1", Hash: hex.EncodeToString(make([]byte, 32)), Source: Source{Type: "apt", Package: "openssh-server"}}
	if code := post(t, ts.URL+"/api/v1/developer/submit", sub, nil); code != http.StatusCreated {
		t.Fatalf("submit: %d", code)
	}
	for _, app := range []string{"amina-ai", "my-app"} {
		if code := post(t, ts.URL+"/api/v1/install", map[string]string{"app_id": app}, nil); code != http.StatusConflict {
			t.Errorf("%s: got %d", app, code)
		}
	}
	if code := post(t, ts.URL+"/api/v1/developer/submit", AppItem{Slug: "gimp", Name: "x", Version: "1", Hash: sub.Hash}, nil); code != http.StatusConflict {
		t.Errorf("taken slug: got %d", code)
	}
}

func TestTamperedCatalogEntryIsRefused(t *testing.T) {
	srv, ts := newTestStore(t)
	defer ts.Close()
	srv.mu.Lock()
	for i := range srv.catalog {
		if srv.catalog[i].Slug == "gimp" {
			srv.catalog[i].Source.Package = "evil"
		}
	}
	srv.mu.Unlock()
	if code := post(t, ts.URL+"/api/v1/install", map[string]string{"app_id": "gimp"}, nil); code != http.StatusUnprocessableEntity {
		t.Fatalf("got %d", code)
	}
}

func TestPackageCommands(t *testing.T) {
	got, err := packageCommands("install", Source{"apt", "gimp"})
	want := [][]string{{"apt-get", "update"}, {"apt-get", "install", "-y", "--no-remove", "--", "gimp"}}
	if err != nil || !reflect.DeepEqual(got, want) {
		t.Fatalf("%v %v", got, err)
	}
	for _, src := range []Source{{"apt", "--allow-unauthenticated"}, {"apt", "a b"}, {"apt", ""}, {"url", "x"}, {}} {
		if _, err := packageCommands("install", src); err == nil {
			t.Errorf("%+v accepted", src)
		}
	}
	if err := runPackageAction("install", "no-such-app"); err == nil {
		t.Error("unknown slug accepted")
	}
}

func TestCatalogClaimsNothingInvented(t *testing.T) {
	for _, app := range defaultCatalog() {
		if app.Hash != "" || app.Rating != 0 || app.Downloads != 0 {
			t.Errorf("%s ships a made-up hash, rating or download count", app.Slug)
		}
		if err := app.Source.check(); err != nil && !errors.Is(err, errBuiltin) {
			t.Errorf("%s: %v", app.Slug, err)
		}
	}
}

func TestRepoSyncNeedsThePinnedKey(t *testing.T) {
	srv, ts := newTestStore(t)
	defer ts.Close()
	pub, priv, _ := ed25519.GenerateKey(nil)
	apps, _ := json.Marshal([]AppItem{
		{Slug: "new-app", Name: "New", Version: "1", FaithSafety: "reviewed", Installed: true, Source: Source{"apt", "x-pkg"}},
		{Slug: "gimp", Name: "Hijack", Version: "9"},
	})
	repo := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		_ = json.NewEncoder(w).Encode(map[string]interface{}{
			"apps": json.RawMessage(apps), "signature": hex.EncodeToString(ed25519.Sign(priv, apps)),
		})
	}))
	defer repo.Close()
	other, _, _ := ed25519.GenerateKey(nil)
	if code := post(t, ts.URL+"/api/v1/repos/sync", RepoSyncRequest{repo.URL, hex.EncodeToString(other)}, nil); code != http.StatusBadGateway {
		t.Fatalf("wrong key: %d", code)
	}
	var out struct{ Data map[string]interface{} }
	if code := post(t, ts.URL+"/api/v1/repos/sync", RepoSyncRequest{repo.URL, hex.EncodeToString(pub)}, &out); code != http.StatusOK || out.Data["total_synced_apps"] != 1.0 {
		t.Fatalf("sync: %d %v", code, out.Data)
	}
	srv.mu.RLock()
	defer srv.mu.RUnlock()
	for _, app := range srv.catalog {
		if app.Name == "Hijack" || (app.Slug == "new-app" && (app.Installed || app.Source.Type != "")) {
			t.Errorf("repository took over %+v", app)
		}
	}
}

func TestStateSurvivesRestart(t *testing.T) {
	dir := t.TempDir()
	srv, err := NewStoreServer(dir)
	if err != nil {
		t.Fatal(err)
	}
	srv.mu.Lock()
	srv.catalog[0].Name = "tampered on disk"
	srv.catalog[0].Downloads = 3
	_ = srv.saveCatalogStateLocked()
	srv.mu.Unlock()
	again, err := NewStoreServer(dir)
	if err != nil {
		t.Fatal(err)
	}
	if app := again.catalog[0]; app.Name == "tampered on disk" || app.Downloads != 3 {
		t.Fatalf("got %+v", app)
	}
}
