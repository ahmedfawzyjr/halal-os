package main

import (
	"crypto/hmac"
	"crypto/rand"
	"crypto/sha256"
	"encoding/base64"
	"encoding/hex"
	"encoding/json"
	"errors"
	"fmt"
	"log"
	"net"
	"net/http"
	"os"
	"path/filepath"
	"sort"
	"strconv"
	"strings"
	"sync"
	"time"
)

const (
	maxJSONBody    = 32 << 20 // ceiling for every non-file request
	maxPollWait    = 30 * time.Second
	maxListPage    = 1000
	deletedUserTag = "deleted-account"
)

// apiError is an error that is safe to show to the caller.
type apiError struct {
	code       int
	msg        string
	data       interface{}
	retryAfter time.Duration
}

func (e *apiError) Error() string { return e.msg }

func fail(code int, format string, args ...interface{}) error {
	return &apiError{code: code, msg: fmt.Sprintf(format, args...)}
}

func failData(code int, data interface{}, msg string) error {
	return &apiError{code: code, msg: msg, data: data}
}

type publicHandler func(w http.ResponseWriter, r *http.Request) error
type userHandler func(w http.ResponseWriter, r *http.Request, user string) error

// public adapts an error-returning handler. Unknown errors are logged and hidden from the caller.
func (s *CloudServer) public(h publicHandler) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		if enableCORS(w, r) {
			return
		}
		if err := h(w, r); err != nil {
			s.writeError(w, r, err)
		}
	}
}

// authed adapts a handler that needs a valid bearer token.
func (s *CloudServer) authed(h userHandler) http.HandlerFunc {
	return s.public(func(w http.ResponseWriter, r *http.Request) error {
		claims, _, err := s.authenticate(r)
		if err != nil {
			return fail(http.StatusUnauthorized, "%s", err.Error())
		}
		return h(w, r, claims.Sub)
	})
}

func (s *CloudServer) writeError(w http.ResponseWriter, r *http.Request, err error) {
	var ae *apiError
	var tooBig *http.MaxBytesError
	switch {
	case errors.As(err, &ae):
	case errors.As(err, &tooBig):
		ae = &apiError{code: http.StatusRequestEntityTooLarge, msg: "Request body too large"}
	default:
		log.Printf("%s %s: %v", r.Method, redactedPath(r.URL.Path), err)
		ae = &apiError{code: http.StatusInternalServerError, msg: "Internal error"}
	}
	if ae.retryAfter > 0 {
		w.Header().Set("Retry-After", strconv.Itoa(int(ae.retryAfter.Seconds())+1))
	}
	w.Header().Set("Content-Type", "application/json")
	s.writeJSON(w, ae.code, APIResponse{Status: "error", Message: ae.msg, Data: ae.data})
}

// redactedPath keeps share-link tokens out of the log.
func redactedPath(p string) string {
	if strings.HasPrefix(p, sharePrefix) {
		return sharePrefix + "[redacted]"
	}
	return p
}

func (s *CloudServer) reply(w http.ResponseWriter, code int, msg string, data interface{}) error {
	s.writeJSON(w, code, APIResponse{Status: "success", Message: msg, Data: data})
	return nil
}

func decodeBody(r *http.Request, v interface{}) error {
	if err := json.NewDecoder(r.Body).Decode(v); err != nil {
		var tooBig *http.MaxBytesError
		if errors.As(err, &tooBig) {
			return err
		}
		return fail(http.StatusBadRequest, "Invalid JSON payload")
	}
	return nil
}

func randomBytes(n int) ([]byte, error) {
	b := make([]byte, n)
	_, err := rand.Read(b)
	return b, err
}

func randomToken() (string, error) {
	b, err := randomBytes(32)
	return base64.RawURLEncoding.EncodeToString(b), err
}

func randomID(prefix string) (string, error) {
	b, err := randomBytes(12)
	return prefix + hex.EncodeToString(b), err
}

// hashToken is how high-entropy tokens are kept at rest. Lookups by this hash do not leak the token through timing.
func hashToken(token string) string {
	sum := sha256.Sum256([]byte(token))
	return hex.EncodeToString(sum[:])
}

func (s *CloudServer) deriveKey(label, id string) []byte {
	mac := hmac.New(sha256.New, s.backupKey)
	mac.Write([]byte(label + "\x00" + id))
	return mac.Sum(nil)
}

// stateFiles lists everything persisted as JSON besides the original five files.
func (s *CloudServer) stateFiles() map[string]interface{} {
	return map[string]interface{}{
		"files":        &s.files,
		"file_changes": &s.fileChanges,
		"share_links":  &s.shareLinks,
		"documents":    &s.docs,
		"snapshots":    &s.snapshots,
		"schedules":    &s.schedules,
		"accounts":     &s.teams,
		"chats":        &s.chats,
		"key_bundles":  &s.keyBundles,
		"bookmarks":    &s.bookmarks,
		"vaults":       &s.vaults,
		"oidc_clients": &s.oidcClients,
		"oidc_grants":  &s.oidcGrants,
		"audit":        &s.audit,
	}
}

// loadJSON refuses corrupt state: starting empty would overwrite the user's data on the next save.
func loadJSON(path string, v interface{}) error {
	raw, err := os.ReadFile(path)
	if errors.Is(err, os.ErrNotExist) {
		return nil
	}
	if err != nil {
		return err
	}
	if err := json.Unmarshal(raw, v); err != nil {
		return fmt.Errorf("corrupt state file %s: %w", path, err)
	}
	return nil
}

func (s *CloudServer) statePath(name string) string {
	if name == "users" {
		return s.usersPath()
	}
	return filepath.Join(s.dataDir, name+".json")
}

func (s *CloudServer) saveLocked(names ...string) error {
	all := s.stateFiles()
	all["users"], all["cloud_ledger"], all["messages"], all["channels"], all["revoked_jtis"] =
		s.users, s.Blocks, s.messages, s.channels, s.revokedJTIs
	for _, n := range names {
		v, ok := all[n]
		if !ok {
			return fmt.Errorf("unknown state %q", n)
		}
		if err := s.saveJSONLocked(s.statePath(n), v, 0600); err != nil {
			return err
		}
	}
	return nil
}

// update runs fn under the write lock, persists the named state and wakes long polls.
// fn must validate before it changes anything.
func (s *CloudServer) update(fn func() error, names ...string) error {
	s.mu.Lock()
	defer s.mu.Unlock()
	if err := fn(); err != nil {
		return err
	}
	if err := s.saveLocked(names...); err != nil {
		return err
	}
	s.emptyTrashLocked()
	s.broadcastLocked()
	return nil
}

func (s *CloudServer) view(fn func() error) error {
	s.mu.RLock()
	defer s.mu.RUnlock()
	return fn()
}

func (s *CloudServer) broadcastLocked() {
	close(s.changed)
	s.changed = make(chan struct{})
}

// poll blocks until ready (called under the read lock) is true, the wait ends, or the client or server goes away.
func (s *CloudServer) poll(r *http.Request, ready func() bool) error {
	wait := time.Duration(0)
	if q := r.URL.Query().Get("wait"); q != "" {
		n, err := strconv.Atoi(q)
		if err != nil || n < 0 {
			return fail(http.StatusBadRequest, "wait must be a number of seconds")
		}
		if wait = time.Duration(n) * time.Second; wait > maxPollWait {
			wait = maxPollWait
		}
	}
	timer := time.NewTimer(wait)
	defer timer.Stop()
	for {
		s.mu.RLock()
		ok, ch := ready(), s.changed
		s.mu.RUnlock()
		if ok || wait == 0 {
			return nil
		}
		select {
		case <-ch:
		case <-timer.C:
			return nil
		case <-r.Context().Done():
			return nil
		case <-s.stop:
			return nil
		}
	}
}

func queryInt(r *http.Request, name string) (int64, error) {
	q := r.URL.Query().Get(name)
	if q == "" {
		return 0, nil
	}
	n, err := strconv.ParseInt(q, 10, 64)
	if err != nil || n < 0 {
		return 0, fail(http.StatusBadRequest, "%s must be a non-negative number", name)
	}
	return n, nil
}

// attemptLimiter locks a key out after too many unsuccessful guesses. Attempts are counted before the
// credential is checked so that parallel guesses cannot slip through.
type attemptLimiter struct {
	mu  sync.Mutex
	now func() time.Time
	m   map[string]*attempts
}

type attempts struct {
	count int
	reset time.Time
}

const attemptWindow = 15 * time.Minute

func (l *attemptLimiter) take(key string, max int) error {
	l.mu.Lock()
	defer l.mu.Unlock()
	now := l.now()
	a := l.m[key]
	if a == nil || !now.Before(a.reset) {
		a = &attempts{reset: now.Add(attemptWindow)}
		l.m[key] = a
	}
	if a.count >= max {
		return &apiError{code: http.StatusTooManyRequests, msg: "Too many attempts, try again later", retryAfter: a.reset.Sub(now)}
	}
	a.count++
	return nil
}

func (l *attemptLimiter) clear(keys ...string) {
	l.mu.Lock()
	defer l.mu.Unlock()
	for _, k := range keys {
		delete(l.m, k)
	}
}

func (l *attemptLimiter) purge() {
	l.mu.Lock()
	defer l.mu.Unlock()
	now := l.now()
	for k, a := range l.m {
		if !now.Before(a.reset) {
			delete(l.m, k)
		}
	}
}

func clientIP(r *http.Request) string {
	host, _, err := net.SplitHostPort(r.RemoteAddr)
	if err != nil {
		return r.RemoteAddr
	}
	return host
}

// guard counts one credential guess for an account: 10 per client address, 50 from anywhere, per 15 minutes.
// Call the returned function once the credential proved right.
func (s *CloudServer) guard(r *http.Request, kind, subject string) (func(), error) {
	id := kind + ":" + hashToken(subject)
	local := id + "@" + clientIP(r)
	if err := s.limiter.take(local, 10); err != nil {
		return nil, err
	}
	if err := s.limiter.take(id, 50); err != nil {
		return nil, err
	}
	return func() { s.limiter.clear(local, id) }, nil
}

// AuditEvent is the account's own activity log; it never leaves the account.
type AuditEvent struct {
	At     time.Time `json:"at"`
	Event  string    `json:"event"`
	Detail string    `json:"detail,omitempty"`
}

const maxAuditEvents = 200

func (s *CloudServer) auditLocked(user, event, detail string) {
	log := append(append([]AuditEvent(nil), s.audit[user]...), AuditEvent{At: s.nowFunc().UTC(), Event: event, Detail: detail})
	if len(log) > maxAuditEvents {
		log = log[len(log)-maxAuditEvents:]
	}
	s.audit[user] = log
}

func (s *CloudServer) nextBlockIDLocked() int {
	max := 0
	for i := range s.Blocks {
		if s.Blocks[i].ID > max {
			max = s.Blocks[i].ID
		}
	}
	return max + 1
}

func (s *CloudServer) nextMessageIDLocked() int {
	max := 0
	for i := range s.messages {
		if s.messages[i].ID > max {
			max = s.messages[i].ID
		}
	}
	return max + 1
}

func sortedKeys[V any](m map[string]V) []string {
	out := make([]string, 0, len(m))
	for k := range m {
		out = append(out, k)
	}
	sort.Strings(out)
	return out
}

// StartBackground runs the maintenance loop (scheduled backups, expiry, retention) until Close.
func (s *CloudServer) StartBackground(tick time.Duration) {
	s.wg.Add(1)
	go func() {
		defer s.wg.Done()
		t := time.NewTicker(tick)
		defer t.Stop()
		for {
			select {
			case <-s.stop:
				return
			case <-t.C:
				s.runMaintenance()
			}
		}
	}()
}

// Close stops background work and wakes long polls. It is safe to call more than once.
func (s *CloudServer) Close() {
	s.stopOnce.Do(func() { close(s.stop) })
	s.wg.Wait()
}

func (s *CloudServer) runMaintenance() {
	s.runDueBackups()
	if err := s.purgeExpired(); err != nil {
		log.Printf("maintenance: %v", err)
	}
	s.limiter.purge()
}

// purgeExpired drops whatever has outlived its purpose, including messages past a member's retention setting.
func (s *CloudServer) purgeExpired() error {
	now := s.nowFunc()
	s.mu.Lock()
	defer s.mu.Unlock()
	dirty := map[string]bool{}
	for jti, exp := range s.revokedJTIs {
		if now.Unix() >= exp {
			delete(s.revokedJTIs, jti)
			dirty["revoked_jtis"] = true
		}
	}
	for h, l := range s.shareLinks {
		if !l.ExpiresAt.IsZero() && !now.Before(l.ExpiresAt) {
			delete(s.shareLinks, h)
			dirty["share_links"] = true
		}
	}
	for id, exp := range s.usedChallenges {
		if !now.Before(exp) {
			delete(s.usedChallenges, id)
		}
	}
	s.purgeCallsLocked(now)
	s.purgeOIDCLocked(now)
	kept := make([]E2EMessage, 0, len(s.messages))
	for _, m := range s.messages {
		if !s.messageExpiredLocked(m, now) {
			kept = append(kept, m)
		}
	}
	if len(kept) != len(s.messages) {
		s.messages = kept
		dirty["messages"] = true
	}
	if s.purgeChatsLocked(now) {
		dirty["chats"] = true
	}
	return s.saveLocked(sortedKeys(dirty)...)
}
