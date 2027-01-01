package main

import (
	"crypto/ed25519"
	"encoding/hex"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"net/http"
	"net/url"
	"strings"
	"time"
)

const maxManifestBytes = 8 << 20

var repoClient = &http.Client{
	Timeout: 30 * time.Second,
	CheckRedirect: func(req *http.Request, via []*http.Request) error {
		if len(via) > 5 || !allowedRepoURL(req.URL) {
			return errors.New("redirect refused")
		}
		return nil
	},
}

func allowedRepoURL(u *url.URL) bool {
	local := u.Hostname() == "127.0.0.1" || u.Hostname() == "localhost"
	return u.Host != "" && (u.Scheme == "https" || (u.Scheme == "http" && local))
}

// fetchRepo downloads <repo>/manifest.json and checks it against the key the
// caller pinned; the key inside the manifest is never trusted on its own.
func fetchRepo(repo *url.URL, pinned ed25519.PublicKey) ([]AppItem, error) {
	resp, err := repoClient.Get(strings.TrimRight(repo.String(), "/") + "/manifest.json")
	if err != nil {
		return nil, err
	}
	defer resp.Body.Close()
	if resp.StatusCode != http.StatusOK {
		return nil, fmt.Errorf("repository answered %s", resp.Status)
	}
	var m struct {
		Signature string          `json:"signature"`
		Apps      json.RawMessage `json:"apps"`
	}
	if err := json.NewDecoder(io.LimitReader(resp.Body, maxManifestBytes)).Decode(&m); err != nil {
		return nil, fmt.Errorf("invalid manifest: %w", err)
	}
	if err := verifyEd25519Hex(pinned, m.Apps, m.Signature); err != nil {
		return nil, err
	}
	var apps []AppItem
	if err := json.Unmarshal(m.Apps, &apps); err != nil {
		return nil, fmt.Errorf("invalid app list: %w", err)
	}
	return apps, nil
}

// mergeRepo adds or updates apps of a verified repository. Only root's compiled
// catalog may be installed, so a repository can list apps but not run code.
func (s *StoreServer) mergeRepo(origin string, apps []AppItem) int {
	s.mu.Lock()
	defer s.mu.Unlock()
	merged := 0
	for _, app := range apps {
		if !slugRE.MatchString(app.Slug) || app.Name == "" || app.Version == "" {
			continue
		}
		app.Origin, app.Installed, app.Downloads, app.Rating, app.Source = origin, false, 0, 0, Source{}
		at := -1
		for i := range s.catalog {
			if s.catalog[i].Slug == app.Slug {
				at = i
			}
		}
		if at >= 0 && s.catalog[at].Origin != origin {
			continue // never replace an app that came from elsewhere
		}
		if at >= 0 {
			app.ID = s.catalog[at].ID
			app.Signature = signApp(s.privKey, app)
			s.catalog[at] = app
		} else {
			app.ID = s.nextIDLocked()
			app.Signature = signApp(s.privKey, app)
			s.catalog = append(s.catalog, app)
		}
		merged++
	}
	_ = s.saveCatalogStateLocked()
	return merged
}

func (s *StoreServer) repoSyncHandler(w http.ResponseWriter, r *http.Request) {
	setCORS(w)
	fail := func(code int, msg string) {
		w.WriteHeader(code)
		_ = json.NewEncoder(w).Encode(Response{Status: "Error", Message: msg})
	}
	if r.Method == http.MethodOptions {
		w.WriteHeader(http.StatusNoContent)
		return
	}
	if r.Method != http.MethodPost {
		fail(http.StatusMethodNotAllowed, "Method not allowed")
		return
	}
	var req RepoSyncRequest
	if err := json.NewDecoder(io.LimitReader(r.Body, 1<<16)).Decode(&req); err != nil || req.RepoURL == "" {
		fail(http.StatusBadRequest, "Missing or invalid repo_url")
		return
	}
	repo, err := url.Parse(req.RepoURL)
	if err != nil || !allowedRepoURL(repo) {
		fail(http.StatusBadRequest, "Repository URL must use HTTPS (except localhost)")
		return
	}
	key, err := hex.DecodeString(req.PublicKey)
	if err != nil || len(key) != ed25519.PublicKeySize {
		fail(http.StatusBadRequest, "public_key must be the repository's Ed25519 key in hex")
		return
	}
	apps, err := fetchRepo(repo, key)
	if err != nil {
		fail(http.StatusBadGateway, err.Error())
		return
	}
	merged := s.mergeRepo(repo.String(), apps)
	_ = json.NewEncoder(w).Encode(Response{
		Status:  "Success",
		Message: fmt.Sprintf("%d app(s) synced from %s", merged, repo.Host),
		Data: map[string]interface{}{
			"repo_url":          repo.String(),
			"signature_status":  "VERIFIED",
			"total_synced_apps": merged,
			"last_sync_utc":     time.Now().UTC().Format(time.RFC3339),
		},
	})
}
