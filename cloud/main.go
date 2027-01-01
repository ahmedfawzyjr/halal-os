package main

import (
	"context"
	"crypto/rand"
	"crypto/rsa"
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"errors"
	"fmt"
	"log"
	"net/http"
	"os"
	"os/signal"
	"path/filepath"
	"strings"
	"sync"
	"sync/atomic"
	"syscall"
	"time"
	_ "time/tzdata" // the container image has no zone files, and profiles name their zone
)

type SyncPayload struct {
	DeviceID  string    `json:"device_id"`
	Timestamp time.Time `json:"timestamp"`
	DataHash  string    `json:"data_hash"`
	DataType  string    `json:"data_type"`
	Key       string    `json:"key,omitempty"`
	Payload   string    `json:"payload"`
}

type StoredBlock struct {
	ID        int       `json:"id"`
	Owner     string    `json:"owner"`
	DeviceID  string    `json:"device_id"`
	Timestamp time.Time `json:"timestamp"`
	DataHash  string    `json:"data_hash"`
	DataType  string    `json:"data_type"`
	Payload   string    `json:"payload"`
	BlockHash string    `json:"block_hash"`
}

type MeshSyncRequest struct {
	PeerDeviceID string        `json:"peer_device_id"`
	NetworkMode  string        `json:"network_mode"`
	Blocks       []StoredBlock `json:"blocks"`
}

type MeshSyncResponse struct {
	AcceptedBlocks []string `json:"accepted_blocks"`
	IgnoredBlocks  []string `json:"ignored_blocks"`
	CurrentHeight  int      `json:"current_height"`
	MeshRootHash   string   `json:"mesh_root_hash"`
}

type UserRecord struct {
	Username          string    `json:"username"`
	SaltHex           string    `json:"salt_hex"`
	HashHex           string    `json:"hash_hex"`
	Iterations        int       `json:"iterations"`
	MFAEnabled        bool      `json:"mfa_enabled"`
	TOTPSecretPending string    `json:"totp_secret_pending,omitempty"`
	TOTPSecret        string    `json:"totp_secret,omitempty"`
	CreatedAt         time.Time `json:"created_at"`

	Subject           string           `json:"subject"`     // random, stable, never reused
	TokenEpoch        string           `json:"token_epoch"` // changing it ends every session
	QuotaBytes        int64            `json:"quota_bytes,omitempty"`
	Profile           Profile          `json:"profile"`
	EmailVerified     bool             `json:"email_verified"`
	EmailTokenHash    string           `json:"email_token_hash,omitempty"`
	EmailTokenExpires time.Time        `json:"email_token_expires"`
	Privacy           *PrivacySettings `json:"privacy,omitempty"`
	RecoveryHashes    []string         `json:"recovery_hashes,omitempty"`
	Devices           []DeviceKey      `json:"devices,omitempty"`
}

type PeerNode struct {
	PeerID      string    `json:"peer_id"`
	Address     string    `json:"address"`
	DeviceType  string    `json:"device_type"`
	LastSeenUTC time.Time `json:"last_seen_utc"`
}

type SignalMessage struct {
	FromPeerID string    `json:"from_peer_id"`
	ToPeerID   string    `json:"to_peer_id"`
	SignalType string    `json:"signal_type"`
	SDPOrICE   string    `json:"payload"`
	CreatedAt  time.Time `json:"created_at"`
}

type APIResponse struct {
	Status    string      `json:"status"`
	Message   string      `json:"message"`
	Data      interface{} `json:"data,omitempty"`
	Timestamp string      `json:"timestamp"`
}

type CloudServer struct {
	mu           sync.RWMutex
	dataDir      string
	jwtSecret    []byte
	backupKey    []byte
	Blocks       []StoredBlock
	users        map[string]UserRecord
	revokedJTIs  map[string]int64
	peers        map[string][]PeerNode // by account
	signals      map[string][]SignalMessage
	messages     []E2EMessage
	channels     []CommunityChannel
	nowFunc      func() time.Time
	reqTotal     atomic.Int64
	authFailures atomic.Int64

	files       map[string]*FileRecord
	fileChanges map[string][]FileChange
	shareLinks  map[string]*ShareLink // by token hash
	docs        map[string]*Document
	snapshots   map[string]*Snapshot
	schedules   map[string]*BackupSchedule
	teams       map[string]*Team
	chats       map[string]*GroupChat
	keyBundles  map[string]*KeyBundle
	bookmarks   map[string]*BookmarkSet
	vaults      map[string]*Vault
	oidcClients map[string]*OIDCClient
	oidcGrants  map[string]map[string]OIDCGrant
	audit       map[string][]AuditEvent

	// Rebuilt or started afresh with the process.
	chunks         map[string]map[string]*chunkInfo
	trash          []trashedChunk
	calls          map[string]*CallRoom
	usedChallenges map[string]time.Time
	backupBusy     map[string]bool
	oidc           oidcState
	limiter        *attemptLimiter

	targets      map[string]BackupTarget
	mailer       Mailer
	issuer       string
	defaultQuota int64
	maxUpload    int64

	keyOnce   sync.Once
	keyErr    error
	oidcKey   *rsa.PrivateKey
	oidcKeyID string

	changed  chan struct{} // closed and replaced on every change
	stop     chan struct{}
	stopOnce sync.Once
	wg       sync.WaitGroup
}

func NewCloudServer(dataDir string, jwtSecret []byte) (*CloudServer, error) {
	if dataDir == "" {
		dataDir = filepath.Join(".", "data")
	}
	if err := os.MkdirAll(filepath.Join(dataDir, "backups"), 0700); err != nil {
		return nil, fmt.Errorf("create dataDir: %w", err)
	}
	secret := jwtSecret
	if len(secret) == 0 {
		if envSecret := os.Getenv("HALAL_CLOUD_SECRET"); len(envSecret) >= 16 {
			secret = []byte(envSecret)
		} else {
			secretPath := filepath.Join(dataDir, "jwt.secret")
			if raw, err := os.ReadFile(secretPath); err == nil && len(raw) >= 32 {
				secret = raw
			} else {
				secret = make([]byte, 32)
				if _, err := rand.Read(secret); err != nil {
					return nil, err
				}
				if err := os.WriteFile(secretPath, secret, 0600); err != nil {
					return nil, err
				}
			}
		}
	}
	srv := &CloudServer{
		dataDir:     dataDir,
		jwtSecret:   secret,
		backupKey:   DeriveBackupKey(secret),
		Blocks:      make([]StoredBlock, 0),
		users:       make(map[string]UserRecord),
		revokedJTIs: make(map[string]int64),
		peers:       make(map[string][]PeerNode),
		signals:     make(map[string][]SignalMessage),
		messages:    make([]E2EMessage, 0),
		channels:    make([]CommunityChannel, 0),
		nowFunc:     time.Now,

		files:       make(map[string]*FileRecord),
		fileChanges: make(map[string][]FileChange),
		shareLinks:  make(map[string]*ShareLink),
		docs:        make(map[string]*Document),
		snapshots:   make(map[string]*Snapshot),
		schedules:   make(map[string]*BackupSchedule),
		teams:       make(map[string]*Team),
		chats:       make(map[string]*GroupChat),
		keyBundles:  make(map[string]*KeyBundle),
		bookmarks:   make(map[string]*BookmarkSet),
		vaults:      make(map[string]*Vault),
		oidcClients: make(map[string]*OIDCClient),
		oidcGrants:  make(map[string]map[string]OIDCGrant),
		audit:       make(map[string][]AuditEvent),

		calls:          make(map[string]*CallRoom),
		usedChallenges: make(map[string]time.Time),
		backupBusy:     make(map[string]bool),
		oidc:           newOIDCState(),
		issuer:         issuerFromEnv(),
		defaultQuota:   envBytes("HALAL_CLOUD_QUOTA_BYTES", defaultQuota),
		maxUpload:      envBytes("HALAL_CLOUD_MAX_FILE_BYTES", defaultMaxUpload),
		changed:        make(chan struct{}),
		stop:           make(chan struct{}),
	}
	srv.limiter = &attemptLimiter{now: func() time.Time { return srv.nowFunc() }, m: make(map[string]*attempts)}
	var err error
	if srv.targets, err = targetsFromEnv(); err != nil {
		return nil, err
	}
	if srv.mailer, err = mailerFromEnv(); err != nil {
		return nil, err
	}
	if err := srv.loadState(); err != nil {
		return nil, err
	}
	if err := srv.rebuildChunks(); err != nil {
		return nil, err
	}
	return srv, nil
}

func atomicWriteFile(path string, data []byte, perm os.FileMode) error {
	tmp := path + ".tmp"
	if err := os.WriteFile(tmp, data, perm); err != nil {
		return err
	}
	return os.Rename(tmp, path)
}

func (s *CloudServer) usersPath() string   { return filepath.Join(s.dataDir, "users.json") }
func (s *CloudServer) ledgerPath() string  { return filepath.Join(s.dataDir, "cloud_ledger.json") }
func (s *CloudServer) revokedPath() string { return filepath.Join(s.dataDir, "revoked_jtis.json") }
func (s *CloudServer) chanPath() string    { return filepath.Join(s.dataDir, "channels.json") }

func (s *CloudServer) loadState() error {
	state := s.stateFiles()
	state["users"], state["cloud_ledger"], state["revoked_jtis"], state["messages"], state["channels"] =
		&s.users, &s.Blocks, &s.revokedJTIs, &s.messages, &s.channels
	for _, name := range sortedKeys(state) {
		if err := loadJSON(s.statePath(name), state[name]); err != nil {
			return err
		}
	}
	upgraded := false
	for name, rec := range s.users { // accounts from before these fields existed
		if rec.Subject == "" {
			subject, _, err := newAccountKeys()
			if err != nil {
				return err
			}
			rec.Subject = subject
			s.users[name] = rec
			upgraded = true
		}
	}
	if upgraded {
		return s.saveLocked("users")
	}
	return nil
}

func (s *CloudServer) saveJSONLocked(path string, val interface{}, perm os.FileMode) error {
	data, err := json.MarshalIndent(val, "", "  ")
	if err != nil {
		return err
	}
	return atomicWriteFile(path, data, perm)
}

func computeBlockHash(deviceID, dataType, dataHash, payload string) string {
	h := sha256.New()
	h.Write([]byte(fmt.Sprintf("%s:%s:%s:%s", deviceID, dataType, dataHash, payload)))
	return hex.EncodeToString(h.Sum(nil))
}

func enableCORS(w http.ResponseWriter, r *http.Request) bool {
	w.Header().Set("Access-Control-Allow-Methods", "GET, HEAD, POST, PUT, PATCH, DELETE, OPTIONS")
	w.Header().Set("Access-Control-Allow-Headers", "Content-Type, Authorization, X-Halal-Device-ID, Range, If-Match, If-None-Match, If-Range, X-Share-Password")
	w.Header().Set("Content-Type", "application/json")
	if r.Method == http.MethodOptions {
		w.WriteHeader(http.StatusNoContent)
		return true
	}
	return false
}

func (s *CloudServer) writeJSON(w http.ResponseWriter, code int, resp APIResponse) {
	if resp.Timestamp == "" {
		resp.Timestamp = s.nowFunc().UTC().Format(time.RFC3339)
	}
	w.WriteHeader(code)
	_ = json.NewEncoder(w).Encode(resp)
}

func (s *CloudServer) authenticate(r *http.Request) (JWTClaims, string, error) {
	authHeader := strings.TrimSpace(r.Header.Get("Authorization"))
	if authHeader == "" || !strings.HasPrefix(authHeader, "Bearer ") {
		return JWTClaims{}, "", fmt.Errorf("missing Bearer authorization header")
	}
	token := strings.TrimSpace(strings.TrimPrefix(authHeader, "Bearer "))
	if token == "" {
		return JWTClaims{}, "", fmt.Errorf("empty bearer token")
	}
	claims, err := VerifyJWT(s.jwtSecret, token, s.nowFunc())
	if err != nil {
		return JWTClaims{}, "", err
	}
	s.mu.RLock()
	_, revoked := s.revokedJTIs[claims.JTI]
	live := s.sessionLiveLocked(claims.Sub, claims.Epoch)
	s.mu.RUnlock()
	if revoked || !live {
		return JWTClaims{}, "", fmt.Errorf("token has been revoked")
	}
	return claims, token, nil
}

func (s *CloudServer) healthHandler(w http.ResponseWriter, r *http.Request) {
	if enableCORS(w, r) {
		return
	}
	s.writeJSON(w, http.StatusOK, APIResponse{
		Status:  "healthy",
		Message: "Halal Cloud E2EE Sovereign Synchronization Engine is operational",
		Data: map[string]interface{}{
			"service":     "halal-cloud-e2ee",
			"version":     "3.0.0",
			"auth":        "PBKDF2-HMAC-SHA256 + HS256 JWT + TOTP MFA",
			"encryption":  "AES-256-GCM",
			"sovereignty": "Self-Hosted Zero-Telemetry Ledger",
		},
	})
}

func (s *CloudServer) metricsHandler(w http.ResponseWriter, r *http.Request) {
	s.mu.RLock()
	blocks, users, msgs, chans := len(s.Blocks), len(s.users), len(s.messages), len(s.channels)
	s.mu.RUnlock()
	w.Header().Set("Content-Type", "text/plain; version=0.0.4")
	fmt.Fprintf(w, "# HELP halal_cloud_requests_total Total HTTP requests\n# TYPE halal_cloud_requests_total counter\nhalal_cloud_requests_total %d\n", s.reqTotal.Load())
	fmt.Fprintf(w, "# HELP halal_cloud_auth_failures_total Failed login attempts\n# TYPE halal_cloud_auth_failures_total counter\nhalal_cloud_auth_failures_total %d\n", s.authFailures.Load())
	fmt.Fprintf(w, "# HELP halal_cloud_blocks_total Synced ledger blocks\n# TYPE halal_cloud_blocks_total gauge\nhalal_cloud_blocks_total %d\n", blocks)
	fmt.Fprintf(w, "# HELP halal_cloud_users_total Registered users\n# TYPE halal_cloud_users_total gauge\nhalal_cloud_users_total %d\n", users)
	fmt.Fprintf(w, "# HELP halal_cloud_messages_total Stored E2E messages\n# TYPE halal_cloud_messages_total gauge\nhalal_cloud_messages_total %d\n", msgs)
	fmt.Fprintf(w, "# HELP halal_cloud_channels_total Community channels\n# TYPE halal_cloud_channels_total gauge\nhalal_cloud_channels_total %d\n", chans)
}

func (s *CloudServer) statusHandler(w http.ResponseWriter, r *http.Request) {
	if enableCORS(w, r) {
		return
	}
	s.mu.RLock()
	b, u, p, m, c := len(s.Blocks), len(s.users), 0, len(s.messages), len(s.channels)
	for _, l := range s.peers {
		p += len(l)
	}
	s.mu.RUnlock()
	s.writeJSON(w, http.StatusOK, APIResponse{
		Status:  "success",
		Message: "Cloud node status summary",
		Data: map[string]interface{}{
			"status": "active", "total_synced_blocks": b, "registered_users": u,
			"active_peers": p, "total_messages": m, "total_channels": c,
		},
	})
}

func (s *CloudServer) authRegisterHandler(w http.ResponseWriter, r *http.Request) {
	if enableCORS(w, r) {
		return
	}
	if r.Method != http.MethodPost {
		s.writeJSON(w, http.StatusMethodNotAllowed, APIResponse{Status: "error", Message: "Method not allowed"})
		return
	}
	var req struct {
		Username string `json:"username"`
		Password string `json:"password"`
	}
	if err := json.NewDecoder(r.Body).Decode(&req); err != nil {
		s.writeJSON(w, http.StatusBadRequest, APIResponse{Status: "error", Message: "Invalid JSON payload"})
		return
	}
	req.Username = strings.TrimSpace(req.Username)
	if !plainText(req.Username, 64) || strings.Contains(req.Username, "\n") || req.Username == deletedUserTag {
		s.writeJSON(w, http.StatusBadRequest, APIResponse{Status: "error", Message: "Username must be at most 64 bytes of plain text"})
		return
	}
	if len(req.Username) < 3 || len(req.Password) < 8 {
		s.writeJSON(w, http.StatusBadRequest, APIResponse{Status: "error", Message: "Username >= 3 and password >= 8 chars required"})
		return
	}
	saltHex, hashHex, iters, err := HashPassword(req.Password)
	if err != nil {
		s.writeJSON(w, http.StatusInternalServerError, APIResponse{Status: "error", Message: "Failed to hash password"})
		return
	}
	subject, epoch, err := newAccountKeys()
	if err != nil {
		s.writeJSON(w, http.StatusInternalServerError, APIResponse{Status: "error", Message: "Failed to create account"})
		return
	}
	rec := UserRecord{
		Username: req.Username, SaltHex: saltHex, HashHex: hashHex, Iterations: iters, CreatedAt: s.nowFunc().UTC(),
		Subject: subject, TokenEpoch: epoch,
	}
	if err := s.update(func() error {
		if _, exists := s.users[req.Username]; exists {
			return fail(http.StatusConflict, "Username already registered")
		}
		s.users[req.Username] = rec
		return nil
	}, "users"); err != nil {
		s.writeError(w, r, err)
		return
	}
	token, claims, err := signSession(s.jwtSecret, req.Username, epoch, s.nowFunc())
	if err != nil {
		s.writeJSON(w, http.StatusInternalServerError, APIResponse{Status: "error", Message: "Failed to issue token"})
		return
	}
	s.writeJSON(w, http.StatusCreated, APIResponse{
		Status: "success", Message: "Account registered successfully",
		Data: map[string]interface{}{"token": token, "username": claims.Sub, "expires_at": claims.EXP, "expires_in": int(jwtTTL.Seconds())},
	})
}

func (s *CloudServer) authLoginHandler(w http.ResponseWriter, r *http.Request) {
	if enableCORS(w, r) {
		return
	}
	if r.Method != http.MethodPost {
		s.writeJSON(w, http.StatusMethodNotAllowed, APIResponse{Status: "error", Message: "Method not allowed"})
		return
	}
	var req struct {
		Username string `json:"username"`
		Password string `json:"password"`
		TOTPCode string `json:"totp_code"`
	}
	if err := json.NewDecoder(r.Body).Decode(&req); err != nil {
		s.writeJSON(w, http.StatusBadRequest, APIResponse{Status: "error", Message: "Invalid JSON payload"})
		return
	}
	req.Username = strings.TrimSpace(req.Username)
	rec, err := s.checkLogin(r, req.Username, req.Password, req.TOTPCode)
	if err != nil {
		s.writeError(w, r, err)
		return
	}
	if err := s.update(func() error {
		s.auditLocked(rec.Username, "login", "password")
		return nil
	}, "audit"); err != nil {
		s.writeError(w, r, err)
		return
	}
	data, err := s.issueToken(rec)
	if err != nil {
		s.writeJSON(w, http.StatusInternalServerError, APIResponse{Status: "error", Message: "Failed to issue token"})
		return
	}
	s.writeJSON(w, http.StatusOK, APIResponse{Status: "success", Message: "Authentication successful", Data: data})
}

func (s *CloudServer) authMFASetupHandler(w http.ResponseWriter, r *http.Request) {
	if enableCORS(w, r) {
		return
	}
	if r.Method != http.MethodPost {
		s.writeJSON(w, http.StatusMethodNotAllowed, APIResponse{Status: "error", Message: "Method not allowed"})
		return
	}
	claims, _, err := s.authenticate(r)
	if err != nil {
		s.writeJSON(w, http.StatusUnauthorized, APIResponse{Status: "error", Message: err.Error()})
		return
	}
	secret, err := GenerateTOTPSecret()
	if err != nil {
		s.writeJSON(w, http.StatusInternalServerError, APIResponse{Status: "error", Message: "Failed to generate TOTP secret"})
		return
	}
	s.mu.Lock()
	u := s.users[claims.Sub]
	u.TOTPSecretPending = secret
	s.users[claims.Sub] = u
	_ = s.saveJSONLocked(s.usersPath(), s.users, 0600)
	s.mu.Unlock()
	uri := fmt.Sprintf("otpauth://totp/HalalOS:%s?secret=%s&issuer=HalalOS", claims.Sub, secret)
	s.writeJSON(w, http.StatusOK, APIResponse{
		Status: "success", Message: "TOTP secret generated; verify code to activate MFA",
		Data: map[string]interface{}{"secret": secret, "otpauth_uri": uri},
	})
}

func (s *CloudServer) authMFAVerifyHandler(w http.ResponseWriter, r *http.Request) {
	if enableCORS(w, r) {
		return
	}
	if r.Method != http.MethodPost {
		s.writeJSON(w, http.StatusMethodNotAllowed, APIResponse{Status: "error", Message: "Method not allowed"})
		return
	}
	claims, _, err := s.authenticate(r)
	if err != nil {
		s.writeJSON(w, http.StatusUnauthorized, APIResponse{Status: "error", Message: err.Error()})
		return
	}
	var req struct {
		Code string `json:"code"`
	}
	if err := json.NewDecoder(r.Body).Decode(&req); err != nil {
		s.writeJSON(w, http.StatusBadRequest, APIResponse{Status: "error", Message: "Invalid JSON"})
		return
	}
	s.mu.Lock()
	u := s.users[claims.Sub]
	if u.TOTPSecretPending == "" || !VerifyTOTP(u.TOTPSecretPending, req.Code, s.nowFunc()) {
		s.mu.Unlock()
		s.writeJSON(w, http.StatusUnauthorized, APIResponse{Status: "error", Message: "Invalid TOTP verification code"})
		return
	}
	u.TOTPSecret = u.TOTPSecretPending
	u.TOTPSecretPending = ""
	u.MFAEnabled = true
	s.users[claims.Sub] = u
	_ = s.saveJSONLocked(s.usersPath(), s.users, 0600)
	s.mu.Unlock()
	s.writeJSON(w, http.StatusOK, APIResponse{Status: "success", Message: "MFA activated successfully"})
}

func (s *CloudServer) authValidateHandler(w http.ResponseWriter, r *http.Request) {
	if enableCORS(w, r) {
		return
	}
	claims, _, err := s.authenticate(r)
	if err != nil {
		s.writeJSON(w, http.StatusUnauthorized, APIResponse{Status: "error", Message: err.Error()})
		return
	}
	s.writeJSON(w, http.StatusOK, APIResponse{
		Status: "success", Message: "Token signature and expiration verified",
		Data: map[string]interface{}{"valid": true, "verified": true, "username": claims.Sub, "jti": claims.JTI, "expires_at": claims.EXP},
	})
}

func (s *CloudServer) authLogoutHandler(w http.ResponseWriter, r *http.Request) {
	if enableCORS(w, r) {
		return
	}
	if r.Method != http.MethodPost {
		s.writeJSON(w, http.StatusMethodNotAllowed, APIResponse{Status: "error", Message: "Method not allowed"})
		return
	}
	claims, _, err := s.authenticate(r)
	if err != nil {
		s.writeJSON(w, http.StatusUnauthorized, APIResponse{Status: "error", Message: err.Error()})
		return
	}
	s.mu.Lock()
	s.revokedJTIs[claims.JTI] = claims.EXP
	_ = s.saveJSONLocked(s.revokedPath(), s.revokedJTIs, 0600)
	s.mu.Unlock()
	s.writeJSON(w, http.StatusOK, APIResponse{Status: "success", Message: "Token revoked successfully"})
}

func (s *CloudServer) dataSyncPushHandler(w http.ResponseWriter, r *http.Request) {
	if enableCORS(w, r) {
		return
	}
	if r.Method != http.MethodPost {
		s.writeJSON(w, http.StatusMethodNotAllowed, APIResponse{Status: "error", Message: "Method not allowed"})
		return
	}
	claims, _, err := s.authenticate(r)
	if err != nil {
		s.writeJSON(w, http.StatusUnauthorized, APIResponse{Status: "error", Message: err.Error()})
		return
	}
	var sd SyncPayload
	if err := json.NewDecoder(r.Body).Decode(&sd); err != nil {
		s.writeJSON(w, http.StatusBadRequest, APIResponse{Status: "error", Message: "Invalid sync payload"})
		return
	}
	if sd.DataType == "" && sd.Key != "" {
		sd.DataType = sd.Key
	}
	if sd.DeviceID == "" {
		sd.DeviceID = "halal-desktop-primary"
	}
	if sd.DataHash == "" {
		sum := sha256.Sum256([]byte(sd.Payload))
		sd.DataHash = hex.EncodeToString(sum[:])
	}
	if sd.Timestamp.IsZero() {
		sd.Timestamp = s.nowFunc().UTC()
	}
	bh := computeBlockHash(sd.DeviceID, sd.DataType, sd.DataHash, sd.Payload)
	var nb StoredBlock
	total := 0
	if err := s.update(func() error {
		if s.users[claims.Sub].privacy().RequireEncryptedSync && !looksEncrypted(sd.Payload) {
			return fail(http.StatusUnprocessableEntity, "Your privacy settings accept only client-encrypted payloads (base64)")
		}
		if err := s.reserveLocked(claims.Sub, int64(len(sd.Payload))); err != nil {
			return err
		}
		nb = StoredBlock{
			ID: s.nextBlockIDLocked(), Owner: claims.Sub, DeviceID: sd.DeviceID, Timestamp: sd.Timestamp,
			DataHash: sd.DataHash, DataType: sd.DataType, Payload: sd.Payload, BlockHash: bh,
		}
		s.Blocks = append(s.Blocks, nb)
		total = len(s.Blocks)
		return nil
	}, "cloud_ledger"); err != nil {
		s.writeError(w, r, err)
		return
	}
	s.writeJSON(w, http.StatusOK, APIResponse{
		Status: "success", Message: "Sync block appended to ledger",
		Data: map[string]interface{}{"block_id": nb.ID, "block_hash": bh, "total_blocks": total, "synced_at": nb.Timestamp.Format(time.RFC3339)},
	})
}

func (s *CloudServer) dataSyncPullHandler(w http.ResponseWriter, r *http.Request) {
	if enableCORS(w, r) {
		return
	}
	claims, _, err := s.authenticate(r)
	if err != nil {
		s.writeJSON(w, http.StatusUnauthorized, APIResponse{Status: "error", Message: err.Error()})
		return
	}
	dataType, deviceID := r.URL.Query().Get("type"), r.URL.Query().Get("device_id")
	s.mu.RLock()
	filtered := make([]StoredBlock, 0)
	for _, b := range s.Blocks {
		if b.Owner != claims.Sub {
			continue
		}
		if dataType != "" && b.DataType != dataType {
			continue
		}
		if deviceID != "" && b.DeviceID != deviceID {
			continue
		}
		filtered = append(filtered, b)
	}
	s.mu.RUnlock()
	s.writeJSON(w, http.StatusOK, APIResponse{
		Status: "success", Message: fmt.Sprintf("Retrieved %d sync blocks", len(filtered)),
		Data: map[string]interface{}{"blocks": filtered, "total_count": len(filtered)},
	})
}

func (s *CloudServer) dataSyncVersionsHandler(w http.ResponseWriter, r *http.Request) {
	if enableCORS(w, r) {
		return
	}
	claims, _, err := s.authenticate(r)
	if err != nil {
		s.writeJSON(w, http.StatusUnauthorized, APIResponse{Status: "error", Message: err.Error()})
		return
	}
	dt := r.URL.Query().Get("type")
	s.mu.RLock()
	versions := make([]map[string]interface{}, 0)
	for _, b := range s.Blocks {
		if b.Owner == claims.Sub && (dt == "" || b.DataType == dt) {
			versions = append(versions, map[string]interface{}{
				"version": len(versions) + 1, "block_id": b.ID, "data_type": b.DataType,
				"block_hash": b.BlockHash, "timestamp": b.Timestamp.Format(time.RFC3339),
			})
		}
	}
	s.mu.RUnlock()
	s.writeJSON(w, http.StatusOK, APIResponse{
		Status: "success", Message: fmt.Sprintf("Found %d version(s)", len(versions)),
		Data: map[string]interface{}{"versions": versions},
	})
}

func (s *CloudServer) dataSyncSelectiveHandler(w http.ResponseWriter, r *http.Request) {
	if enableCORS(w, r) {
		return
	}
	claims, _, err := s.authenticate(r)
	if err != nil {
		s.writeJSON(w, http.StatusUnauthorized, APIResponse{Status: "error", Message: err.Error()})
		return
	}
	var req struct {
		Types []string `json:"types"`
	}
	if err := json.NewDecoder(r.Body).Decode(&req); err != nil {
		s.writeJSON(w, http.StatusBadRequest, APIResponse{Status: "error", Message: "Invalid JSON"})
		return
	}
	wanted := make(map[string]bool, len(req.Types))
	for _, t := range req.Types {
		wanted[t] = true
	}
	s.mu.RLock()
	out := make([]StoredBlock, 0)
	for _, b := range s.Blocks {
		if b.Owner == claims.Sub && wanted[b.DataType] {
			out = append(out, b)
		}
	}
	s.mu.RUnlock()
	s.writeJSON(w, http.StatusOK, APIResponse{
		Status: "success", Message: fmt.Sprintf("Selective sync returned %d block(s)", len(out)),
		Data: map[string]interface{}{"blocks": out, "total_count": len(out)},
	})
}

func (s *CloudServer) dataSyncMeshHandler(w http.ResponseWriter, r *http.Request) {
	if enableCORS(w, r) {
		return
	}
	if r.Method != http.MethodPost {
		s.writeJSON(w, http.StatusMethodNotAllowed, APIResponse{Status: "error", Message: "Method not allowed"})
		return
	}
	claims, _, err := s.authenticate(r)
	if err != nil {
		s.writeJSON(w, http.StatusUnauthorized, APIResponse{Status: "error", Message: err.Error()})
		return
	}
	var req MeshSyncRequest
	if err := json.NewDecoder(r.Body).Decode(&req); err != nil {
		s.writeJSON(w, http.StatusBadRequest, APIResponse{Status: "error", Message: "Invalid mesh payload"})
		return
	}
	var incomingBytes int64
	for _, b := range req.Blocks {
		incomingBytes += int64(len(b.Payload))
	}
	s.mu.Lock()
	if err := s.reserveLocked(claims.Sub, incomingBytes); err != nil {
		s.mu.Unlock()
		s.writeError(w, r, err)
		return
	}
	encryptedOnly := s.users[claims.Sub].privacy().RequireEncryptedSync
	existing := make(map[string]bool, len(s.Blocks))
	for _, b := range s.Blocks {
		if b.Owner == claims.Sub { // another account's blocks must not hide or reveal anything here
			existing[b.BlockHash] = true
		}
	}
	accepted, ignored := make([]string, 0), make([]string, 0)
	for _, incoming := range req.Blocks {
		if incoming.BlockHash == "" || existing[incoming.BlockHash] || (encryptedOnly && !looksEncrypted(incoming.Payload)) {
			ignored = append(ignored, incoming.BlockHash)
			continue
		}
		if computeBlockHash(incoming.DeviceID, incoming.DataType, incoming.DataHash, incoming.Payload) != incoming.BlockHash {
			ignored = append(ignored, incoming.BlockHash)
			continue
		}
		incoming.ID = s.nextBlockIDLocked()
		incoming.Owner = claims.Sub
		if incoming.Timestamp.IsZero() {
			incoming.Timestamp = s.nowFunc().UTC()
		}
		s.Blocks = append(s.Blocks, incoming)
		existing[incoming.BlockHash] = true
		accepted = append(accepted, incoming.BlockHash)
	}
	if len(accepted) > 0 {
		_ = s.saveJSONLocked(s.ledgerPath(), s.Blocks, 0600)
	}
	rh := sha256.New()
	for _, b := range s.Blocks {
		rh.Write([]byte(b.BlockHash))
	}
	height, root := len(s.Blocks), hex.EncodeToString(rh.Sum(nil))
	s.mu.Unlock()
	s.writeJSON(w, http.StatusOK, APIResponse{
		Status: "success", Message: fmt.Sprintf("Mesh reconciliation complete: %d accepted, %d ignored", len(accepted), len(ignored)),
		Data: MeshSyncResponse{AcceptedBlocks: accepted, IgnoredBlocks: ignored, CurrentHeight: height, MeshRootHash: root},
	})
}

func (s *CloudServer) storageBackupHandler(w http.ResponseWriter, r *http.Request) {
	if enableCORS(w, r) {
		return
	}
	if r.Method != http.MethodPost {
		s.writeJSON(w, http.StatusMethodNotAllowed, APIResponse{Status: "error", Message: "Method not allowed"})
		return
	}
	claims, _, err := s.authenticate(r)
	if err != nil {
		s.writeJSON(w, http.StatusUnauthorized, APIResponse{Status: "error", Message: err.Error()})
		return
	}
	own := []StoredBlock{}
	s.mu.RLock()
	subject := s.users[claims.Sub].Subject
	for _, b := range s.Blocks {
		if b.Owner == claims.Sub {
			own = append(own, b)
		}
	}
	s.mu.RUnlock()
	totalBlocks := len(own)
	encrypted, err := s.sealLedgerBackup(own)
	if err != nil {
		s.writeJSON(w, http.StatusInternalServerError, APIResponse{Status: "error", Message: "Encryption failed"})
		return
	}
	backupID := fmt.Sprintf("%s%d", ledgerBackupPrefix(subject), s.nowFunc().UnixNano())
	backupPath := filepath.Join(s.dataDir, "backups", backupID+".e2ee.gz")
	if err := atomicWriteFile(backupPath, encrypted, 0600); err != nil {
		s.writeError(w, r, err)
		return
	}
	sum := sha256.Sum256(encrypted)
	backupSHA := hex.EncodeToString(sum[:])
	pqcKP, pqcErr := GenerateWotsKeypair()
	pqcPub, pqcAlg := "", ""
	var pqcSig *WotsSignature
	if pqcErr == nil {
		if sig, sErr := SignWots(pqcKP.SeedHex, []byte(backupSHA)); sErr == nil {
			pqcPub = pqcKP.PublicKeyHex
			pqcAlg = pqcKP.Algorithm
			pqcSig = &sig
		}
	}
	s.writeJSON(w, http.StatusOK, APIResponse{
		Status: "success", Message: "AES-256-GCM encrypted backup written successfully",
		Data: map[string]interface{}{
			"backup_id": backupID, "status": "completed", "total_blocks": totalBlocks,
			"size_bytes": len(encrypted), "sha256": backupSHA, "vault_path": backupPath,
			"algorithm": "AES-256-GCM + gzip", "pqc_algorithm": pqcAlg, "pqc_pubkey": pqcPub, "pqc_merkle_sig": pqcSig,
		},
	})
}

func (s *CloudServer) storageRestoreHandler(w http.ResponseWriter, r *http.Request) {
	if enableCORS(w, r) {
		return
	}
	if r.Method != http.MethodPost {
		s.writeJSON(w, http.StatusMethodNotAllowed, APIResponse{Status: "error", Message: "Method not allowed"})
		return
	}
	claims, _, err := s.authenticate(r)
	if err != nil {
		s.writeJSON(w, http.StatusUnauthorized, APIResponse{Status: "error", Message: err.Error()})
		return
	}
	var req struct {
		BackupID string `json:"backup_id"`
	}
	if err := json.NewDecoder(r.Body).Decode(&req); err != nil || req.BackupID == "" || strings.ContainsAny(req.BackupID, `/\.`) {
		s.writeJSON(w, http.StatusBadRequest, APIResponse{Status: "error", Message: "Invalid backup_id"})
		return
	}
	s.mu.RLock()
	subject := s.users[claims.Sub].Subject
	s.mu.RUnlock()
	old := oldLedgerBackup.MatchString(req.BackupID + ".e2ee.gz")
	encrypted, err := os.ReadFile(filepath.Join(s.dataDir, "backups", req.BackupID+".e2ee.gz"))
	if err != nil || !(old || strings.HasPrefix(req.BackupID, ledgerBackupPrefix(subject))) {
		s.writeJSON(w, http.StatusNotFound, APIResponse{Status: "error", Message: "Backup not found"})
		return
	}
	blocks, err := s.openLedgerBackup(encrypted)
	if err != nil {
		s.writeJSON(w, http.StatusUnprocessableEntity, APIResponse{Status: "error", Message: "Backup decryption or integrity check failed"})
		return
	}
	restored := []StoredBlock{}
	for _, b := range blocks { // older backups hold every account's blocks
		if b.Owner == claims.Sub {
			restored = append(restored, b)
		}
	}
	if old && len(restored) == 0 {
		s.writeJSON(w, http.StatusNotFound, APIResponse{Status: "error", Message: "Backup not found"})
		return
	}
	if err := s.update(func() error {
		s.replaceBlocksLocked(claims.Sub, restored)
		return nil
	}, "cloud_ledger"); err != nil {
		s.writeError(w, r, err)
		return
	}
	s.writeJSON(w, http.StatusOK, APIResponse{
		Status: "success", Message: fmt.Sprintf("Restored %d blocks", len(restored)),
		Data: map[string]interface{}{"backup_id": req.BackupID, "total_blocks": len(restored)},
	})
}

func (s *CloudServer) messagesSendHandler(w http.ResponseWriter, r *http.Request) {
	if enableCORS(w, r) {
		return
	}
	claims, _, err := s.authenticate(r)
	if err != nil {
		s.writeJSON(w, http.StatusUnauthorized, APIResponse{Status: "error", Message: err.Error()})
		return
	}
	var req struct {
		To string `json:"to"`
		cipherMessage
	}
	if err := json.NewDecoder(r.Body).Decode(&req); err != nil || req.To == "" || req.Ciphertext == "" {
		s.writeJSON(w, http.StatusBadRequest, APIResponse{Status: "error", Message: "to and ciphertext required"})
		return
	}
	if len(req.Ciphertext) > maxCiphertext || len(req.Nonce) > 256 {
		s.writeJSON(w, http.StatusRequestEntityTooLarge, APIResponse{Status: "error", Message: "Message is too large; attach a file instead"})
		return
	}
	var msg E2EMessage
	if err := s.update(func() error {
		if err := s.contactAllowedLocked(claims.Sub, req.To, messagesRule); err != nil {
			return err
		}
		if err := s.checkAttachmentsLocked(claims.Sub, req.Attachments); err != nil {
			return err
		}
		if err := s.reserveLocked(claims.Sub, int64(len(req.Ciphertext))); err != nil {
			return err
		}
		msg = E2EMessage{ID: s.nextMessageIDLocked(), From: claims.Sub, To: req.To, Ciphertext: req.Ciphertext, Nonce: req.Nonce, Attachments: req.Attachments, SentAt: s.nowFunc().UTC()}
		s.messages = append(s.messages, msg)
		return nil
	}, "messages"); err != nil {
		s.writeError(w, r, err)
		return
	}
	s.writeJSON(w, http.StatusCreated, APIResponse{Status: "success", Message: "Encrypted message queued", Data: msg})
}

func (s *CloudServer) messagesInboxHandler(w http.ResponseWriter, r *http.Request) {
	if enableCORS(w, r) {
		return
	}
	claims, _, err := s.authenticate(r)
	if err != nil {
		s.writeJSON(w, http.StatusUnauthorized, APIResponse{Status: "error", Message: err.Error()})
		return
	}
	s.mu.RLock()
	inbox := make([]E2EMessage, 0)
	for _, m := range s.messages {
		if (m.To == claims.Sub || m.From == claims.Sub) && !s.messageExpiredLocked(m, s.nowFunc()) {
			inbox = append(inbox, m)
		}
	}
	s.mu.RUnlock()
	s.writeJSON(w, http.StatusOK, APIResponse{Status: "success", Message: fmt.Sprintf("%d message(s)", len(inbox)), Data: map[string]interface{}{"messages": inbox}})
}

func (s *CloudServer) channelsHandler(w http.ResponseWriter, r *http.Request) {
	if enableCORS(w, r) {
		return
	}
	if r.Method == http.MethodPost {
		claims, _, err := s.authenticate(r)
		if err != nil {
			s.writeJSON(w, http.StatusUnauthorized, APIResponse{Status: "error", Message: err.Error()})
			return
		}
		var req struct {
			Name        string `json:"name"`
			Description string `json:"description"`
		}
		if err := json.NewDecoder(r.Body).Decode(&req); err != nil || req.Name == "" {
			s.writeJSON(w, http.StatusBadRequest, APIResponse{Status: "error", Message: "name required"})
			return
		}
		s.mu.Lock()
		ch := CommunityChannel{ID: makeChannelID(req.Name, len(s.channels)), Name: req.Name, Description: req.Description, CreatedBy: claims.Sub, Posts: make([]ChannelPost, 0)}
		s.channels = append(s.channels, ch)
		_ = s.saveJSONLocked(s.chanPath(), s.channels, 0600)
		s.mu.Unlock()
		s.writeJSON(w, http.StatusCreated, APIResponse{Status: "success", Message: "Channel created", Data: ch})
		return
	}
	s.mu.RLock()
	list := make([]CommunityChannel, len(s.channels))
	copy(list, s.channels)
	s.mu.RUnlock()
	s.writeJSON(w, http.StatusOK, APIResponse{Status: "success", Message: fmt.Sprintf("%d channel(s)", len(list)), Data: map[string]interface{}{"channels": list}})
}

func (s *CloudServer) channelsPostHandler(w http.ResponseWriter, r *http.Request) {
	if enableCORS(w, r) {
		return
	}
	claims, _, err := s.authenticate(r)
	if err != nil {
		s.writeJSON(w, http.StatusUnauthorized, APIResponse{Status: "error", Message: err.Error()})
		return
	}
	var req struct {
		ChannelID string `json:"channel_id"`
		Content   string `json:"content"`
	}
	if err := json.NewDecoder(r.Body).Decode(&req); err != nil || req.ChannelID == "" || req.Content == "" {
		s.writeJSON(w, http.StatusBadRequest, APIResponse{Status: "error", Message: "channel_id and content required"})
		return
	}
	s.mu.Lock()
	for i := range s.channels {
		if s.channels[i].ID == req.ChannelID {
			post := ChannelPost{Author: claims.Sub, Content: req.Content, PostedAt: s.nowFunc().UTC()}
			s.channels[i].Posts = append(s.channels[i].Posts, post)
			_ = s.saveJSONLocked(s.chanPath(), s.channels, 0600)
			s.mu.Unlock()
			s.writeJSON(w, http.StatusCreated, APIResponse{Status: "success", Message: "Post published", Data: post})
			return
		}
	}
	s.mu.Unlock()
	s.writeJSON(w, http.StatusNotFound, APIResponse{Status: "error", Message: "Channel not found"})
}

func (s *CloudServer) searchHandler(w http.ResponseWriter, r *http.Request) {
	if enableCORS(w, r) {
		return
	}
	claims, _, err := s.authenticate(r)
	if err != nil {
		s.writeJSON(w, http.StatusUnauthorized, APIResponse{Status: "error", Message: err.Error()})
		return
	}
	q := strings.ToLower(strings.TrimSpace(r.URL.Query().Get("q")))
	s.mu.RLock()
	blockHits := make([]StoredBlock, 0)
	for _, b := range s.Blocks {
		if b.Owner == claims.Sub && (strings.Contains(strings.ToLower(b.DataType), q) || strings.Contains(strings.ToLower(b.Payload), q)) {
			blockHits = append(blockHits, b)
		}
	}
	chanHits := make([]CommunityChannel, 0)
	for _, ch := range s.channels {
		if strings.Contains(strings.ToLower(ch.Name), q) || strings.Contains(strings.ToLower(ch.Description), q) {
			chanHits = append(chanHits, ch)
		}
	}
	s.mu.RUnlock()
	s.writeJSON(w, http.StatusOK, APIResponse{
		Status: "success", Message: fmt.Sprintf("Search results for '%s'", q),
		Data: map[string]interface{}{"blocks": blockHits, "channels": chanHits},
	})
}

func (s *CloudServer) p2pSignalHandler(w http.ResponseWriter, r *http.Request) {
	if enableCORS(w, r) {
		return
	}
	claims, _, err := s.authenticate(r)
	if err != nil {
		s.writeJSON(w, http.StatusUnauthorized, APIResponse{Status: "error", Message: err.Error()})
		return
	}
	switch r.Method {
	case http.MethodPost:
		var msg SignalMessage
		if err := json.NewDecoder(r.Body).Decode(&msg); err != nil || msg.ToPeerID == "" {
			s.writeJSON(w, http.StatusBadRequest, APIResponse{Status: "error", Message: "Invalid signaling message"})
			return
		}
		msg.CreatedAt = s.nowFunc().UTC()
		s.mu.Lock()
		full := len(s.signals[claims.Sub]) >= maxMailbox
		if !full {
			s.signals[claims.Sub] = append(s.signals[claims.Sub], msg)
		}
		s.mu.Unlock()
		if full {
			s.writeJSON(w, http.StatusTooManyRequests, APIResponse{Status: "error", Message: "Too many undelivered signals"})
			return
		}
		s.writeJSON(w, http.StatusOK, APIResponse{Status: "success", Message: "Signal queued", Data: msg})
	case http.MethodGet:
		peerID := r.URL.Query().Get("peer_id")
		s.mu.Lock()
		delivered, remaining := make([]SignalMessage, 0), make([]SignalMessage, 0)
		for _, m := range s.signals[claims.Sub] {
			if peerID == "" || m.ToPeerID == peerID {
				delivered = append(delivered, m)
			} else {
				remaining = append(remaining, m)
			}
		}
		s.signals[claims.Sub] = remaining
		s.mu.Unlock()
		s.writeJSON(w, http.StatusOK, APIResponse{Status: "success", Message: fmt.Sprintf("Retrieved %d signal(s)", len(delivered)), Data: map[string]interface{}{"signals": delivered}})
	default:
		s.writeJSON(w, http.StatusMethodNotAllowed, APIResponse{Status: "error", Message: "Method not allowed"})
	}
}

func (s *CloudServer) p2pPeersHandler(w http.ResponseWriter, r *http.Request) {
	if enableCORS(w, r) {
		return
	}
	claims, _, err := s.authenticate(r)
	if err != nil {
		s.writeJSON(w, http.StatusUnauthorized, APIResponse{Status: "error", Message: err.Error()})
		return
	}
	s.mu.Lock()
	peers := append([]PeerNode{}, s.peers[claims.Sub]...)
	s.mu.Unlock()
	if r.Method == http.MethodPost {
		var p PeerNode
		if err := json.NewDecoder(r.Body).Decode(&p); err != nil || p.PeerID == "" || len(peers) >= 100 {
			s.writeJSON(w, http.StatusBadRequest, APIResponse{Status: "error", Message: "peer_id required, at most 100 peers"})
			return
		}
		p.LastSeenUTC = s.nowFunc().UTC()
		s.mu.Lock()
		peers = []PeerNode{p}
		for _, old := range s.peers[claims.Sub] {
			if old.PeerID != p.PeerID {
				peers = append(peers, old)
			}
		}
		s.peers[claims.Sub] = append([]PeerNode{}, peers...)
		s.mu.Unlock()
	}
	s.writeJSON(w, http.StatusOK, APIResponse{
		Status: "success", Message: fmt.Sprintf("Discovered %d active mesh peers", len(peers)),
		Data: map[string]interface{}{"peers": peers, "total_peers": len(peers), "mesh_status": "ONLINE_DECENTRALIZED"},
	})
}

func (s *CloudServer) pqcKeygenHandler(w http.ResponseWriter, r *http.Request) {
	if enableCORS(w, r) {
		return
	}
	if r.Method != http.MethodPost {
		s.writeJSON(w, http.StatusMethodNotAllowed, APIResponse{Status: "error", Message: "Method not allowed"})
		return
	}
	if _, _, err := s.authenticate(r); err != nil {
		s.writeJSON(w, http.StatusUnauthorized, APIResponse{Status: "error", Message: err.Error()})
		return
	}
	kp, err := GenerateWotsKeypair()
	if err != nil {
		s.writeJSON(w, http.StatusInternalServerError, APIResponse{Status: "error", Message: "Failed to generate WOTS+ keypair"})
		return
	}
	s.writeJSON(w, http.StatusOK, APIResponse{Status: "success", Message: "WOTS+ post-quantum keypair generated", Data: kp})
}

func (s *CloudServer) pqcSignHandler(w http.ResponseWriter, r *http.Request) {
	if enableCORS(w, r) {
		return
	}
	if r.Method != http.MethodPost {
		s.writeJSON(w, http.StatusMethodNotAllowed, APIResponse{Status: "error", Message: "Method not allowed"})
		return
	}
	if _, _, err := s.authenticate(r); err != nil {
		s.writeJSON(w, http.StatusUnauthorized, APIResponse{Status: "error", Message: err.Error()})
		return
	}
	var req struct {
		SeedHex string `json:"seed_hex"`
		Message string `json:"message"`
	}
	if err := json.NewDecoder(r.Body).Decode(&req); err != nil || req.SeedHex == "" {
		s.writeJSON(w, http.StatusBadRequest, APIResponse{Status: "error", Message: "seed_hex and message required"})
		return
	}
	sig, err := SignWots(req.SeedHex, []byte(req.Message))
	if err != nil {
		s.writeJSON(w, http.StatusBadRequest, APIResponse{Status: "error", Message: err.Error()})
		return
	}
	s.writeJSON(w, http.StatusOK, APIResponse{Status: "success", Message: "WOTS+ signature created", Data: sig})
}

func (s *CloudServer) pqcVerifyHandler(w http.ResponseWriter, r *http.Request) {
	if enableCORS(w, r) {
		return
	}
	if r.Method != http.MethodPost {
		s.writeJSON(w, http.StatusMethodNotAllowed, APIResponse{Status: "error", Message: "Method not allowed"})
		return
	}
	var req struct {
		PublicKeyHex string        `json:"public_key_hex"`
		Message      string        `json:"message"`
		Signature    WotsSignature `json:"signature"`
	}
	if err := json.NewDecoder(r.Body).Decode(&req); err != nil || req.PublicKeyHex == "" {
		s.writeJSON(w, http.StatusBadRequest, APIResponse{Status: "error", Message: "public_key_hex, message, and signature required"})
		return
	}
	valid, err := VerifyWots(req.PublicKeyHex, []byte(req.Message), req.Signature)
	if err != nil || !valid {
		s.writeJSON(w, http.StatusUnprocessableEntity, APIResponse{Status: "error", Message: "WOTS+ signature verification failed", Data: map[string]bool{"valid": false}})
		return
	}
	s.writeJSON(w, http.StatusOK, APIResponse{Status: "success", Message: "WOTS+ signature verified", Data: map[string]bool{"valid": true}})
}

func (s *CloudServer) Handler() http.Handler {
	mux := http.NewServeMux()
	mux.HandleFunc("/health", s.healthHandler)
	mux.HandleFunc("/metrics", s.metricsHandler)
	mux.HandleFunc("/api/v1/status", s.statusHandler)
	mux.HandleFunc("/api/v1/auth/register", s.authRegisterHandler)
	mux.HandleFunc("/api/v1/auth/login", s.authLoginHandler)
	mux.HandleFunc("/api/v1/auth/mfa/setup", s.authMFASetupHandler)
	mux.HandleFunc("/api/v1/auth/mfa/verify", s.authMFAVerifyHandler)
	mux.HandleFunc("/api/v1/auth/validate", s.authValidateHandler)
	mux.HandleFunc("/api/v1/auth/logout", s.authLogoutHandler)
	mux.HandleFunc("/api/v1/sync/push", s.dataSyncPushHandler)
	mux.HandleFunc("/api/v1/sync/pull", s.dataSyncPullHandler)
	mux.HandleFunc("/api/v1/sync/versions", s.dataSyncVersionsHandler)
	mux.HandleFunc("/api/v1/sync/selective", s.dataSyncSelectiveHandler)
	mux.HandleFunc("/api/v1/sync/mesh", s.dataSyncMeshHandler)
	mux.HandleFunc("/api/v1/storage/backup", s.storageBackupHandler)
	mux.HandleFunc("/api/v1/storage/restore", s.storageRestoreHandler)
	mux.HandleFunc("/api/v1/pqc/keygen", s.pqcKeygenHandler)
	mux.HandleFunc("/api/v1/pqc/sign", s.pqcSignHandler)
	mux.HandleFunc("/api/v1/pqc/verify", s.pqcVerifyHandler)
	mux.HandleFunc("/api/v1/messages/send", s.messagesSendHandler)
	mux.HandleFunc("/api/v1/messages/inbox", s.messagesInboxHandler)
	mux.HandleFunc("/api/v1/channels", s.channelsHandler)
	mux.HandleFunc("/api/v1/channels/post", s.channelsPostHandler)
	mux.HandleFunc("/api/v1/search", s.searchHandler)
	mux.HandleFunc("/api/v1/p2p/signal", s.p2pSignalHandler)
	mux.HandleFunc("/api/v1/p2p/peers", s.p2pPeersHandler)
	// Backward-compatible aliases (strictly authenticated)
	mux.HandleFunc("/api/auth/validate", s.authValidateHandler)
	mux.HandleFunc("/api/sync/push", s.dataSyncPushHandler)
	mux.HandleFunc("/api/storage/backup", s.storageBackupHandler)

	s.routes(mux)

	return guardOrigin(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		s.reqTotal.Add(1)
		if r.Method == http.MethodOptions { // preflight for routes that are bound to one method
			enableCORS(w, r)
			return
		}
		if !isUpload(r) {
			r.Body = http.MaxBytesReader(w, r.Body, maxJSONBody)
		}
		mux.ServeHTTP(w, r)
	}))
}

func main() {
	port := os.Getenv("PORT")
	if port == "" {
		port = "8082"
	}
	addr := listenAddr(port)
	srv, err := NewCloudServer(os.Getenv("HALAL_CLOUD_DATA_DIR"), nil)
	if err != nil {
		log.Fatalf("Failed to initialize Halal Cloud server: %v", err)
	}
	srv.StartBackground(30 * time.Second)
	httpSrv := &http.Server{Addr: addr, Handler: srv.Handler(), ReadHeaderTimeout: 10 * time.Second, IdleTimeout: 2 * time.Minute}
	ctx, cancel := signal.NotifyContext(context.Background(), os.Interrupt, syscall.SIGTERM)
	defer cancel()
	done := make(chan struct{})
	go func() {
		defer close(done)
		<-ctx.Done()
		srv.Close() // ends long polls first, so that Shutdown does not wait for them
		limit, stop := context.WithTimeout(context.Background(), 20*time.Second)
		defer stop()
		if err := httpSrv.Shutdown(limit); err != nil {
			log.Printf("shutdown: %v", err)
		}
	}()
	fmt.Printf("☪ Halal OS Cloud Orchestrator v3.0 on %s\n", addr)
	if err := httpSrv.ListenAndServe(); !errors.Is(err, http.ErrServerClosed) {
		log.Fatal(err)
	}
	<-done
}
