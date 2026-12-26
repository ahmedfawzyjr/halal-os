package main

import (
	"crypto/ed25519"
	"crypto/rand"
	"crypto/sha256"
	"crypto/subtle"
	"encoding/hex"
	"encoding/json"
	"fmt"
	"net/http"
	"os"
	"path/filepath"
	"strings"
	"sync"
	"time"
)

type OSRelease struct {
	Version     string    `json:"version"`
	Channel     string    `json:"channel"`
	SHA256      string    `json:"sha256"`
	Notes       string    `json:"notes"`
	PublishedAt time.Time `json:"published_at"`
	Signature   string    `json:"signature_hex"`
	PublicKey   string    `json:"public_key_hex"`
}

type UpdateState struct {
	CurrentVersion  string      `json:"current_version"`
	PreviousVersion string      `json:"previous_version"`
	StagedVersion   string      `json:"staged_version"`
	State           string      `json:"state"` // idle | staged | applied | rolled_back
	Releases        []OSRelease `json:"releases"`
	History         []string    `json:"history"`
}

type UpdaterService struct {
	mu      sync.RWMutex
	dataDir string
	privKey ed25519.PrivateKey
	pubKey  ed25519.PublicKey
	state   UpdateState

	adminToken string // required to publish, apply or roll back
}

func NewUpdaterService(dataDir string) (*UpdaterService, error) {
	if err := os.MkdirAll(dataDir, 0700); err != nil {
		return nil, err
	}
	keyPath := filepath.Join(dataDir, "updater_ed25519.key")
	var priv ed25519.PrivateKey
	var pub ed25519.PublicKey
	if raw, err := os.ReadFile(keyPath); err == nil && len(raw) == ed25519.PrivateKeySize {
		priv = ed25519.PrivateKey(raw)
		pub = priv.Public().(ed25519.PublicKey)
	} else {
		var err error
		pub, priv, err = ed25519.GenerateKey(rand.Reader)
		if err != nil {
			return nil, err
		}
		if err := os.WriteFile(keyPath, priv, 0600); err != nil {
			return nil, err
		}
	}
	adminToken, err := loadAdminToken(dataDir)
	if err != nil {
		return nil, err
	}
	svc := &UpdaterService{
		dataDir: dataDir,
		privKey: priv,
		pubKey:  pub,
		state: UpdateState{
			CurrentVersion: "2.0.0",
			State:          "idle",
			Releases:       make([]OSRelease, 0),
			History:        make([]string, 0),
		},
		adminToken: adminToken,
	}
	svc.load()
	if len(svc.state.Releases) == 0 {
		sum := sha256.Sum256([]byte("halal-os-base-2.0.0-stable"))
		rel := svc.signRelease("2.0.0", "stable", hex.EncodeToString(sum[:]), "Initial Halal OS 2.0 LTS baseline")
		svc.state.Releases = append(svc.state.Releases, rel)
		svc.save()
	}
	return svc, nil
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

func (u *UpdaterService) statePath() string { return filepath.Join(u.dataDir, "update_state.json") }

func (u *UpdaterService) load() {
	if raw, err := os.ReadFile(u.statePath()); err == nil {
		_ = json.Unmarshal(raw, &u.state)
	}
}

func (u *UpdaterService) save() {
	data, _ := json.MarshalIndent(u.state, "", "  ")
	_ = os.WriteFile(u.statePath(), data, 0600)
}

func releaseCanonicalBytes(version, channel, sha string) []byte {
	return []byte(fmt.Sprintf("%s|%s|%s", version, channel, strings.ToLower(sha)))
}

func (u *UpdaterService) signRelease(version, channel, sha, notes string) OSRelease {
	sig := ed25519.Sign(u.privKey, releaseCanonicalBytes(version, channel, sha))
	return OSRelease{
		Version:     version,
		Channel:     channel,
		SHA256:      strings.ToLower(sha),
		Notes:       notes,
		PublishedAt: time.Now().UTC(),
		Signature:   hex.EncodeToString(sig),
		PublicKey:   hex.EncodeToString(u.pubKey),
	}
}

func (u *UpdaterService) verifyRelease(rel OSRelease) bool {
	if len(rel.SHA256) != 64 {
		return false
	}
	sig, err := hex.DecodeString(rel.Signature)
	if err != nil || len(sig) != ed25519.SignatureSize {
		return false
	}
	pub := u.pubKey
	if rel.PublicKey != "" {
		if decoded, err := hex.DecodeString(rel.PublicKey); err == nil && len(decoded) == ed25519.PublicKeySize {
			pub = ed25519.PublicKey(decoded)
		}
	}
	// Only trust our own root key
	if hex.EncodeToString(pub) != hex.EncodeToString(u.pubKey) {
		return false
	}
	return ed25519.Verify(pub, releaseCanonicalBytes(rel.Version, rel.Channel, rel.SHA256), sig)
}

func (u *UpdaterService) manifestHandler(w http.ResponseWriter, r *http.Request) {
	ch := r.URL.Query().Get("channel")
	if ch == "" {
		ch = "stable"
	}
	u.mu.RLock()
	var latest *OSRelease
	for i := len(u.state.Releases) - 1; i >= 0; i-- {
		if u.state.Releases[i].Channel == ch {
			rel := u.state.Releases[i]
			latest = &rel
			break
		}
	}
	u.mu.RUnlock()
	if latest == nil {
		writeJSON(w, http.StatusNotFound, map[string]interface{}{"status": "error", "message": "No release on channel " + ch})
		return
	}
	writeJSON(w, http.StatusOK, map[string]interface{}{"status": "success", "release": latest})
}

func (u *UpdaterService) publishHandler(w http.ResponseWriter, r *http.Request) {
	if r.Method != http.MethodPost {
		writeJSON(w, http.StatusMethodNotAllowed, map[string]interface{}{"status": "error", "message": "POST required"})
		return
	}
	var req struct {
		Version string `json:"version"`
		Channel string `json:"channel"`
		SHA256  string `json:"sha256"`
		Notes   string `json:"notes"`
	}
	if err := json.NewDecoder(r.Body).Decode(&req); err != nil || req.Version == "" || len(req.SHA256) != 64 {
		writeJSON(w, http.StatusBadRequest, map[string]interface{}{"status": "error", "message": "version and 64-hex sha256 required"})
		return
	}
	if req.Channel == "" {
		req.Channel = "stable"
	}
	if req.Channel != "stable" && req.Channel != "beta" && req.Channel != "lts" {
		writeJSON(w, http.StatusBadRequest, map[string]interface{}{"status": "error", "message": "channel must be stable, beta, or lts"})
		return
	}
	u.mu.Lock()
	rel := u.signRelease(req.Version, req.Channel, req.SHA256, req.Notes)
	u.state.Releases = append(u.state.Releases, rel)
	u.save()
	u.mu.Unlock()
	writeJSON(w, http.StatusCreated, map[string]interface{}{"status": "success", "release": rel})
}

func (u *UpdaterService) applyHandler(w http.ResponseWriter, r *http.Request) {
	if r.Method != http.MethodPost {
		writeJSON(w, http.StatusMethodNotAllowed, map[string]interface{}{"status": "error", "message": "POST required"})
		return
	}
	var rel OSRelease
	if err := json.NewDecoder(r.Body).Decode(&rel); err != nil {
		writeJSON(w, http.StatusBadRequest, map[string]interface{}{"status": "error", "message": "Invalid JSON"})
		return
	}
	if !u.verifyRelease(rel) {
		writeJSON(w, http.StatusUnprocessableEntity, map[string]interface{}{"status": "error", "message": "Ed25519 signature or SHA-256 verification failed"})
		return
	}
	u.mu.Lock()
	u.state.PreviousVersion = u.state.CurrentVersion
	u.state.CurrentVersion = rel.Version
	u.state.StagedVersion = ""
	u.state.State = "applied"
	u.state.History = append(u.state.History, fmt.Sprintf("%s: applied %s (prev %s)", time.Now().UTC().Format(time.RFC3339), rel.Version, u.state.PreviousVersion))
	u.save()
	snap := u.state
	u.mu.Unlock()
	writeJSON(w, http.StatusOK, map[string]interface{}{"status": "success", "current_version": snap.CurrentVersion, "previous_version": snap.PreviousVersion, "state": snap.State})
}

func (u *UpdaterService) rollbackHandler(w http.ResponseWriter, r *http.Request) {
	if r.Method != http.MethodPost {
		writeJSON(w, http.StatusMethodNotAllowed, map[string]interface{}{"status": "error", "message": "POST required"})
		return
	}
	u.mu.Lock()
	if u.state.PreviousVersion == "" {
		u.mu.Unlock()
		writeJSON(w, http.StatusConflict, map[string]interface{}{"status": "error", "message": "No previous version available for rollback"})
		return
	}
	cur := u.state.CurrentVersion
	u.state.CurrentVersion = u.state.PreviousVersion
	u.state.PreviousVersion = cur
	u.state.State = "rolled_back"
	u.state.History = append(u.state.History, fmt.Sprintf("%s: rolled_back to %s", time.Now().UTC().Format(time.RFC3339), u.state.CurrentVersion))
	u.save()
	snap := u.state
	u.mu.Unlock()
	writeJSON(w, http.StatusOK, map[string]interface{}{"status": "success", "current_version": snap.CurrentVersion, "state": snap.State})
}

func (u *UpdaterService) statusHandler(w http.ResponseWriter, _ *http.Request) {
	u.mu.RLock()
	snap := u.state
	u.mu.RUnlock()
	writeJSON(w, http.StatusOK, map[string]interface{}{
		"status": "success", "current_version": snap.CurrentVersion, "previous_version": snap.PreviousVersion,
		"state": snap.State, "release_count": len(snap.Releases), "history": snap.History,
		"public_key_hex": hex.EncodeToString(u.pubKey),
	})
}
