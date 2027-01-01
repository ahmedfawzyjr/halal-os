package main

import (
	"context"
	"crypto/rand"
	"crypto/subtle"
	"encoding/hex"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"net/http"
	"net/url"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"sync"
	"time"
)

const defaultUpdateURL = "https://github.com/ahmedfawzyjr/halal-os/releases/latest/download/halal-release.json"

// UpdaterService is the unprivileged half: it finds and downloads releases.
// The root half (update_root.go) checks them again and switches versions.
type UpdaterService struct {
	mu       sync.Mutex
	dataDir  string
	url      string
	layout   updateLayout
	client   *http.Client
	latest   *OSRelease
	busy     string // what runs now, "" when idle
	lastErr  string
	startJob func(ctx context.Context, unit string) error

	adminToken string // required to apply or roll back
}

func NewUpdaterService(dataDir string) (*UpdaterService, error) {
	if err := os.MkdirAll(filepath.Join(dataDir, "staged"), 0700); err != nil {
		return nil, err
	}
	adminToken, err := loadAdminToken(dataDir)
	if err != nil {
		return nil, err
	}
	u := &UpdaterService{
		dataDir:    dataDir,
		url:        os.Getenv("HALAL_UPDATE_URL"),
		layout:     systemLayout,
		client:     &http.Client{Timeout: 30 * time.Minute, CheckRedirect: refuseInsecure},
		startJob:   startUnit,
		adminToken: adminToken,
	}
	if u.url == "" {
		u.url = defaultUpdateURL
	}
	return u, nil
}

func startUnit(ctx context.Context, unit string) error {
	out, err := exec.CommandContext(ctx, "systemctl", "start", "--no-ask-password", unit).CombinedOutput()
	if err != nil {
		return fmt.Errorf("%s: %v: %s", unit, err, strings.TrimSpace(string(out)))
	}
	return nil
}

func secureURL(u *url.URL) bool {
	local := u.Hostname() == "127.0.0.1" || u.Hostname() == "localhost"
	return u.Scheme == "https" || (u.Scheme == "http" && local)
}

func refuseInsecure(req *http.Request, via []*http.Request) error {
	if len(via) > 5 || !secureURL(req.URL) {
		return errors.New("redirect refused")
	}
	return nil
}

// loadAdminToken takes HALAL_UPDATE_ADMIN_TOKEN, else the token stored in the data
// directory, creating it on first start so the service is never open by default.
func loadAdminToken(dataDir string) (string, error) {
	const minLen = 32
	if token := os.Getenv("HALAL_UPDATE_ADMIN_TOKEN"); token != "" {
		if len(token) < minLen {
			return "", fmt.Errorf("HALAL_UPDATE_ADMIN_TOKEN must have at least %d characters", minLen)
		}
		return token, nil
	}
	path := filepath.Join(dataDir, "admin.token")
	raw, err := os.ReadFile(path)
	if err == nil {
		token := strings.TrimSpace(string(raw))
		if len(token) < minLen {
			return "", fmt.Errorf("%s is damaged: delete it to generate a new token", path)
		}
		return token, nil
	}
	if !os.IsNotExist(err) {
		return "", err
	}
	buf := make([]byte, 32)
	if _, err := rand.Read(buf); err != nil {
		return "", err
	}
	token := hex.EncodeToString(buf)
	return token, os.WriteFile(path, []byte(token+"\n"), 0600)
}

func (u *UpdaterService) requireAdmin(next http.HandlerFunc) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		token, ok := strings.CutPrefix(r.Header.Get("Authorization"), "Bearer ")
		if !ok || subtle.ConstantTimeCompare([]byte(token), []byte(u.adminToken)) != 1 {
			w.Header().Set("WWW-Authenticate", "Bearer")
			writeJSON(w, http.StatusUnauthorized, map[string]interface{}{"status": "error", "message": "Update admin token required"})
			return
		}
		next(w, r)
	}
}

// get opens an update file; names are resolved against the manifest's address.
func (u *UpdaterService) get(ctx context.Context, ref string) (io.ReadCloser, error) {
	base, err := url.Parse(u.url)
	if err != nil {
		return nil, err
	}
	target, err := base.Parse(ref)
	if err != nil || !secureURL(target) {
		return nil, fmt.Errorf("refused update address %q", ref)
	}
	req, err := http.NewRequestWithContext(ctx, http.MethodGet, target.String(), nil)
	if err != nil {
		return nil, err
	}
	resp, err := u.client.Do(req)
	if err != nil {
		return nil, err
	}
	if resp.StatusCode != http.StatusOK {
		resp.Body.Close()
		return nil, fmt.Errorf("%s answered %s", target.Host, resp.Status)
	}
	return resp.Body, nil
}

func (u *UpdaterService) fetchLatest(ctx context.Context) (*OSRelease, error) {
	body, err := u.get(ctx, "")
	if err != nil {
		return nil, err
	}
	defer body.Close()
	var rel OSRelease
	if err := json.NewDecoder(io.LimitReader(body, 1<<20)).Decode(&rel); err != nil {
		return nil, fmt.Errorf("invalid release file: %w", err)
	}
	pub, err := u.layout.publicKey()
	if err != nil {
		return nil, err
	}
	if err := rel.verify(pub); err != nil {
		return nil, err
	}
	return &rel, nil
}

// stage downloads the bundle next to its release file for the root half.
func (u *UpdaterService) stage(ctx context.Context, rel *OSRelease) error {
	body, err := u.get(ctx, rel.Bundle)
	if err != nil {
		return err
	}
	defer body.Close()
	base := filepath.Join(u.dataDir, "staged", rel.Version)
	f, err := os.Create(base + ".tar.gz")
	if err != nil {
		return err
	}
	n, err := io.Copy(f, io.LimitReader(body, maxBundleBytes+1))
	if cerr := f.Close(); err == nil {
		err = cerr
	}
	if err == nil && n > maxBundleBytes {
		err = errors.New("bundle is too large")
	}
	if err != nil {
		_ = os.Remove(base + ".tar.gz")
		return err
	}
	raw, err := json.Marshal(rel)
	if err != nil {
		return err
	}
	return os.WriteFile(base+".json", raw, 0600)
}

func (u *UpdaterService) checkHandler(w http.ResponseWriter, r *http.Request) {
	rel, err := u.fetchLatest(r.Context())
	if err != nil {
		writeJSON(w, http.StatusBadGateway, map[string]interface{}{"status": "error", "message": err.Error()})
		return
	}
	u.mu.Lock()
	u.latest = rel
	u.mu.Unlock()
	current := u.layout.currentVersion()
	writeJSON(w, http.StatusOK, map[string]interface{}{
		"status": "success", "release": rel, "current_version": current,
		"update_available": newerVersion(rel.Version, current),
	})
}

// run starts a background step unless one is already running.
func (u *UpdaterService) run(w http.ResponseWriter, what string, step func(ctx context.Context) error) {
	u.mu.Lock()
	if u.busy != "" {
		busy := u.busy
		u.mu.Unlock()
		writeJSON(w, http.StatusConflict, map[string]interface{}{"status": "error", "message": busy + " is already running"})
		return
	}
	u.busy, u.lastErr = what, ""
	u.mu.Unlock()
	go func() {
		ctx, cancel := context.WithTimeout(context.Background(), time.Hour)
		defer cancel()
		err := step(ctx)
		u.mu.Lock()
		defer u.mu.Unlock()
		u.busy = ""
		if err != nil {
			u.lastErr = err.Error()
		}
	}()
	writeJSON(w, http.StatusAccepted, map[string]interface{}{"status": "success", "message": what + " started"})
}

func (u *UpdaterService) applyHandler(w http.ResponseWriter, r *http.Request) {
	if r.Method != http.MethodPost {
		writeJSON(w, http.StatusMethodNotAllowed, map[string]interface{}{"status": "error", "message": "POST required"})
		return
	}
	rel, err := u.fetchLatest(r.Context())
	if err != nil {
		writeJSON(w, http.StatusBadGateway, map[string]interface{}{"status": "error", "message": err.Error()})
		return
	}
	if current := u.layout.currentVersion(); !newerVersion(rel.Version, current) {
		writeJSON(w, http.StatusConflict, map[string]interface{}{"status": "error", "message": "already up to date", "current_version": current})
		return
	}
	u.run(w, "update to "+rel.Version, func(ctx context.Context) error {
		if err := u.stage(ctx, rel); err != nil {
			return err
		}
		return u.startJob(ctx, "halal-update@"+rel.Version+".service")
	})
}

func (u *UpdaterService) rollbackHandler(w http.ResponseWriter, r *http.Request) {
	if r.Method != http.MethodPost {
		writeJSON(w, http.StatusMethodNotAllowed, map[string]interface{}{"status": "error", "message": "POST required"})
		return
	}
	if u.layout.linkVersion("previous") == "" {
		writeJSON(w, http.StatusConflict, map[string]interface{}{"status": "error", "message": "No previous version available for rollback"})
		return
	}
	u.run(w, "rollback", func(ctx context.Context) error {
		return u.startJob(ctx, "halal-update-rollback.service")
	})
}

func (u *UpdaterService) statusHandler(w http.ResponseWriter, _ *http.Request) {
	u.mu.Lock()
	defer u.mu.Unlock()
	_, keyErr := u.layout.publicKey()
	writeJSON(w, http.StatusOK, map[string]interface{}{
		"status":           "success",
		"current_version":  u.layout.currentVersion(),
		"previous_version": u.layout.linkVersion("previous"),
		"latest":           u.latest,
		"running":          u.busy,
		"error":            u.lastErr,
		"last_result":      u.layout.lastResult(),
		"configured":       keyErr == nil,
	})
}
