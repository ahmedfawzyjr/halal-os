package main

import (
	"archive/tar"
	"bytes"
	"compress/gzip"
	"context"
	"encoding/hex"
	"encoding/json"
	"errors"
	"net/http"
	"net/http/httptest"
	"os"
	"path/filepath"
	"strings"
	"testing"
	"time"

	"crypto/ed25519"
)

type tarEntry struct {
	name, body string
	kind       byte
}

func writeBundle(t *testing.T, path string, entries ...tarEntry) {
	t.Helper()
	var buf bytes.Buffer
	gz := gzip.NewWriter(&buf)
	tw := tar.NewWriter(gz)
	for _, e := range entries {
		h := &tar.Header{Name: e.name, Mode: 0755, Size: int64(len(e.body)), Typeflag: e.kind}
		if e.kind == tar.TypeSymlink {
			h.Linkname, h.Size = e.body, 0
		}
		if err := tw.WriteHeader(h); err != nil {
			t.Fatal(err)
		}
		if h.Size > 0 {
			_, _ = tw.Write([]byte(e.body))
		}
	}
	_ = tw.Close()
	_ = gz.Close()
	if err := os.WriteFile(path, buf.Bytes(), 0600); err != nil {
		t.Fatal(err)
	}
}

// updateWorld is a fake machine on version 2.0.0 and a folder served as the
// release site.
type updateWorld struct {
	layout updateLayout
	key    string
	site   string
	failOn string
}

func newUpdateWorld(t *testing.T) *updateWorld {
	t.Helper()
	dir := t.TempDir()
	w := &updateWorld{key: filepath.Join(dir, "release.key"), site: filepath.Join(dir, "site")}
	w.layout = updateLayout{root: filepath.Join(dir, "opt"), pubKey: filepath.Join(dir, "update.pub"), staged: filepath.Join(dir, "staged")}
	w.layout.restart = func() error {
		if w.failOn != "" && w.layout.currentVersion() == w.failOn {
			return errors.New("service crashed")
		}
		return nil
	}
	for _, d := range []string{filepath.Join(w.layout.root, "releases", "2.0.0", "bin"), w.layout.staged, w.site} {
		if err := os.MkdirAll(d, 0755); err != nil {
			t.Fatal(err)
		}
	}
	if err := w.layout.setLink("current", "2.0.0"); err != nil {
		t.Fatal(err)
	}
	seed := bytes.Repeat([]byte{7}, 32)
	_ = os.WriteFile(w.key, []byte(hex.EncodeToString(seed)), 0600)
	pub := ed25519.NewKeyFromSeed(seed).Public().(ed25519.PublicKey)
	_ = os.WriteFile(w.layout.pubKey, []byte(hex.EncodeToString(pub)+"\n"), 0644)
	return w
}

// release puts a signed release in dir under the names the updater stages.
func (w *updateWorld) release(t *testing.T, dir, version string, entries ...tarEntry) OSRelease {
	t.Helper()
	if entries == nil {
		entries = []tarEntry{{"bin/halal-microservices", "v" + version, tar.TypeReg}, {"share/desktop/index.html", "hi", tar.TypeReg}}
	}
	bundle := filepath.Join(dir, version+".tar.gz")
	writeBundle(t, bundle, entries...)
	rel, err := signBundle(bundle, w.key, version, "stable", "notes")
	if err != nil {
		t.Fatal(err)
	}
	raw, _ := json.Marshal(rel)
	_ = os.WriteFile(filepath.Join(dir, version+".json"), raw, 0600)
	return rel
}

func TestUpdateSwitchesFilesAndRollsBack(t *testing.T) {
	w := newUpdateWorld(t)
	w.release(t, w.layout.staged, "2.1.0")
	if err := w.layout.applyStaged("2.1.0"); err != nil {
		t.Fatal(err)
	}
	got, err := os.ReadFile(filepath.Join(w.layout.root, "current", "bin", "halal-microservices"))
	if err != nil || string(got) != "v2.1.0" || w.layout.linkVersion("previous") != "2.0.0" {
		t.Fatalf("%q %v", got, err)
	}
	if err := w.layout.rollback(); err != nil || w.layout.currentVersion() != "2.0.0" || w.layout.linkVersion("previous") != "2.1.0" {
		t.Fatalf("rollback: %v, on %s", err, w.layout.currentVersion())
	}
}

func TestUpdateReturnsWhenServicesFail(t *testing.T) {
	w := newUpdateWorld(t)
	w.failOn = "2.1.0"
	w.release(t, w.layout.staged, "2.1.0")
	if err := w.layout.applyStaged("2.1.0"); err == nil || w.layout.currentVersion() != "2.0.0" {
		t.Fatalf("err %v, on %s", err, w.layout.currentVersion())
	}
}

func TestUpdateRefusesBadReleases(t *testing.T) {
	cases := map[string]func(w *updateWorld) string{
		"changed bundle": func(w *updateWorld) string {
			w.release(t, w.layout.staged, "2.1.0")
			writeBundle(t, filepath.Join(w.layout.staged, "2.1.0.tar.gz"), tarEntry{"bin/halal-microservices", "evil", tar.TypeReg})
			return "2.1.0"
		},
		"other key": func(w *updateWorld) string {
			_ = os.WriteFile(w.key, []byte(strings.Repeat("09", 32)), 0600)
			w.release(t, w.layout.staged, "2.1.0")
			return "2.1.0"
		},
		"downgrade": func(w *updateWorld) string { w.release(t, w.layout.staged, "1.9.0"); return "1.9.0" },
		"renamed release": func(w *updateWorld) string {
			w.release(t, w.layout.staged, "1.9.0")
			for _, ext := range []string{".json", ".tar.gz"} {
				_ = os.Rename(filepath.Join(w.layout.staged, "1.9.0"+ext), filepath.Join(w.layout.staged, "3.0.0"+ext))
			}
			return "3.0.0"
		},
		"path escape": func(w *updateWorld) string {
			w.release(t, w.layout.staged, "2.1.0", tarEntry{"bin/halal-microservices", "x", tar.TypeReg}, tarEntry{"../../evil", "x", tar.TypeReg})
			return "2.1.0"
		},
		"symlink": func(w *updateWorld) string {
			w.release(t, w.layout.staged, "2.1.0", tarEntry{"bin", "/etc", tar.TypeSymlink})
			return "2.1.0"
		},
		"empty bundle": func(w *updateWorld) string {
			w.release(t, w.layout.staged, "2.1.0", tarEntry{"README", "x", tar.TypeReg})
			return "2.1.0"
		},
		"no key": func(w *updateWorld) string {
			w.release(t, w.layout.staged, "2.1.0")
			_ = os.Remove(w.layout.pubKey)
			return "2.1.0"
		},
		"bad name": func(w *updateWorld) string { return "../2.1.0" },
	}
	for name, prepare := range cases {
		t.Run(name, func(t *testing.T) {
			w := newUpdateWorld(t)
			if err := w.layout.applyStaged(prepare(w)); err == nil || w.layout.currentVersion() != "2.0.0" {
				t.Fatalf("err %v, on %s", err, w.layout.currentVersion())
			}
			left, _ := filepath.Glob(filepath.Join(w.layout.root, "releases", ".new-*"))
			if len(left) != 0 {
				t.Errorf("left behind: %v", left)
			}
		})
	}
}

func TestUpdateOverHTTP(t *testing.T) {
	w := newUpdateWorld(t)
	w.release(t, w.site, "2.1.0")
	site := httptest.NewServer(http.FileServer(http.Dir(w.site)))
	defer site.Close()
	t.Setenv("HALAL_UPDATE_URL", site.URL+"/2.1.0.json")
	hub, err := NewServicesHub(t.TempDir(), "all")
	if err != nil {
		t.Fatal(err)
	}
	u := hub.updater
	w.layout.staged = filepath.Join(u.dataDir, "staged")
	u.layout = w.layout
	u.startJob = func(_ context.Context, unit string) error {
		if unit == "halal-update-rollback.service" {
			return w.layout.rollback()
		}
		version, ok := strings.CutPrefix(strings.TrimSuffix(unit, ".service"), "halal-update@")
		if !ok {
			return errors.New("unexpected unit " + unit)
		}
		return w.layout.applyStaged(version)
	}
	ts := httptest.NewServer(hub.Handler())
	defer ts.Close()
	api := ts.URL + "/api/v1/updates/"
	settle := func(version string) {
		t.Helper()
		for i := 0; i < 500; i++ {
			_, st, _ := doReq(t, http.MethodGet, api+"status", nil)
			if st["running"] == "" {
				if st["error"] != "" || st["current_version"] != version {
					t.Fatalf("status: %v", st)
				}
				return
			}
			time.Sleep(5 * time.Millisecond)
		}
		t.Fatal("still running")
	}

	if c, out, _ := doReq(t, http.MethodGet, api+"check", nil); c != 200 || out["update_available"] != true {
		t.Fatalf("check: %d %v", c, out)
	}
	if c, _, _ := doReq(t, http.MethodPost, api+"apply", nil); c != 401 {
		t.Fatalf("apply without a token: %d", c)
	}
	if c, _, _ := doReqAuth(t, http.MethodPost, api+"rollback", nil, u.adminToken); c != 409 {
		t.Fatalf("rollback with nothing before: %d", c)
	}
	if c, out, _ := doReqAuth(t, http.MethodPost, api+"apply", nil, u.adminToken); c != 202 {
		t.Fatalf("apply: %d %v", c, out)
	}
	settle("2.1.0")
	if c, _, _ := doReqAuth(t, http.MethodPost, api+"apply", nil, u.adminToken); c != 409 {
		t.Fatalf("apply when current: %d", c)
	}
	if c, _, _ := doReqAuth(t, http.MethodPost, api+"rollback", nil, u.adminToken); c != 202 {
		t.Fatal("rollback")
	}
	settle("2.0.0")
}

func TestNewerVersion(t *testing.T) {
	for _, c := range []struct {
		a, b string
		want bool
	}{{"2.10.0", "2.9.9", true}, {"2.0.0", "2.0.0", false}, {"1.9.9", "2.0.0", false}, {"2.0.1", "", true}} {
		if newerVersion(c.a, c.b) != c.want {
			t.Errorf("%+v", c)
		}
	}
}
