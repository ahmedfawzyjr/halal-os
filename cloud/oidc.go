package main

import (
	"crypto"
	"crypto/rand"
	"crypto/rsa"
	"crypto/sha256"
	"crypto/subtle"
	"crypto/x509"
	"encoding/base64"
	"encoding/json"
	"encoding/pem"
	"errors"
	"math/big"
	"net"
	"net/http"
	"net/url"
	"os"
	"path/filepath"
	"regexp"
	"strconv"
	"strings"
	"time"
)

const (
	oidcBase       = "/api/v1/oidc/"
	ssoCookie      = "halal_sso"
	ssoTTL         = 12 * time.Hour
	authCodeTTL    = time.Minute
	oidcTokenTTL   = time.Hour
	maxOIDCClients = 50
)

// OIDCClient is an application that may sign users in through this server.
type OIDCClient struct {
	ID           string    `json:"id"`
	Owner        string    `json:"owner"`
	Name         string    `json:"name"`
	RedirectURIs []string  `json:"redirect_uris"`
	SecretHash   string    `json:"secret_hash,omitempty"` // empty for public clients
	CreatedAt    time.Time `json:"created_at"`
}

func (c *OIDCClient) view() map[string]interface{} {
	return map[string]interface{}{"client_id": c.ID, "name": c.Name, "redirect_uris": c.RedirectURIs, "confidential": c.SecretHash != "", "created_at": c.CreatedAt}
}

// OIDCGrant remembers which scopes a user allowed an application.
type OIDCGrant struct {
	Scopes []string  `json:"scopes"`
	At     time.Time `json:"at"`
}

// Sessions, codes and access tokens live in memory, keyed by token hash; a restart only asks users to sign in again.
type ssoSession struct {
	user, epoch string
	authTime    time.Time
	expires     time.Time
}

type authCode struct {
	ssoSession
	client, redirectURI, challenge, nonce string
	scopes                                []string
	used                                  bool
	accessHash                            string
}

type oidcAccess struct {
	user, epoch, client string
	scopes              []string
	expires             time.Time
}

type oidcState struct {
	sessions map[string]*ssoSession
	codes    map[string]*authCode
	access   map[string]*oidcAccess
}

func newOIDCState() oidcState {
	return oidcState{sessions: map[string]*ssoSession{}, codes: map[string]*authCode{}, access: map[string]*oidcAccess{}}
}

func (s *CloudServer) purgeOIDCLocked(now time.Time) {
	for k, v := range s.oidc.sessions {
		if !now.Before(v.expires) {
			delete(s.oidc.sessions, k)
		}
	}
	for k, v := range s.oidc.codes {
		if !now.Before(v.expires) {
			delete(s.oidc.codes, k)
		}
	}
	for k, v := range s.oidc.access {
		if !now.Before(v.expires) {
			delete(s.oidc.access, k)
		}
	}
}

// dropSessionsLocked ends a user's sign-on sessions and everything issued from them.
func (s *CloudServer) dropSessionsLocked(user string) {
	for k, v := range s.oidc.sessions {
		if v.user == user {
			delete(s.oidc.sessions, k)
		}
	}
	for k, v := range s.oidc.codes {
		if v.user == user {
			delete(s.oidc.codes, k)
		}
	}
	for k, v := range s.oidc.access {
		if v.user == user {
			delete(s.oidc.access, k)
		}
	}
}

func issuerFromEnv() string {
	if v := strings.TrimRight(os.Getenv("HALAL_CLOUD_ISSUER"), "/"); v != "" {
		return v
	}
	port := strings.TrimPrefix(os.Getenv("PORT"), ":")
	if port == "" {
		port = "8082"
	}
	return "http://127.0.0.1:" + port
}

// signingKey loads or creates the RSA key that signs ID tokens.
func (s *CloudServer) signingKey() (*rsa.PrivateKey, string, error) {
	s.keyOnce.Do(func() {
		path := filepath.Join(s.dataDir, "oidc_key.pem")
		raw, err := os.ReadFile(path)
		if errors.Is(err, os.ErrNotExist) {
			var key *rsa.PrivateKey
			if key, s.keyErr = rsa.GenerateKey(rand.Reader, 2048); s.keyErr != nil {
				return
			}
			var der []byte
			if der, s.keyErr = x509.MarshalPKCS8PrivateKey(key); s.keyErr != nil {
				return
			}
			raw = pem.EncodeToMemory(&pem.Block{Type: "PRIVATE KEY", Bytes: der})
			err = atomicWriteFile(path, raw, 0600)
		}
		if s.keyErr = err; err != nil {
			return
		}
		block, _ := pem.Decode(raw)
		if block == nil {
			s.keyErr = errors.New("oidc_key.pem is not a PEM file")
			return
		}
		parsed, err := x509.ParsePKCS8PrivateKey(block.Bytes)
		key, ok := parsed.(*rsa.PrivateKey)
		if err != nil || !ok {
			s.keyErr = errors.New("oidc_key.pem does not hold an RSA key")
			return
		}
		s.oidcKey, s.oidcKeyID = key, hashToken(key.N.String())[:16]
	})
	return s.oidcKey, s.oidcKeyID, s.keyErr
}

func rawJSON(w http.ResponseWriter, code int, v interface{}) error {
	w.Header().Set("Content-Type", "application/json")
	w.WriteHeader(code)
	return json.NewEncoder(w).Encode(v)
}

func (s *CloudServer) oidcDiscovery(w http.ResponseWriter, r *http.Request) error {
	base := s.issuer + oidcBase
	return rawJSON(w, http.StatusOK, map[string]interface{}{
		"issuer":                                         s.issuer,
		"authorization_endpoint":                         base + "authorize",
		"token_endpoint":                                 base + "token",
		"userinfo_endpoint":                              base + "userinfo",
		"jwks_uri":                                       base + "jwks",
		"response_types_supported":                       []string{"code"},
		"response_modes_supported":                       []string{"query"},
		"grant_types_supported":                          []string{"authorization_code"},
		"subject_types_supported":                        []string{"public"},
		"id_token_signing_alg_values_supported":          []string{"RS256"},
		"scopes_supported":                               []string{"openid", "profile", "email"},
		"claims_supported":                               []string{"sub", "iss", "aud", "exp", "iat", "auth_time", "nonce", "preferred_username", "name", "locale", "zoneinfo", "email", "email_verified"},
		"token_endpoint_auth_methods_supported":          []string{"none", "client_secret_basic", "client_secret_post"},
		"code_challenge_methods_supported":               []string{"S256"},
		"authorization_response_iss_parameter_supported": true,
	})
}

func (s *CloudServer) oidcJWKS(w http.ResponseWriter, r *http.Request) error {
	key, kid, err := s.signingKey()
	if err != nil {
		return err
	}
	return rawJSON(w, http.StatusOK, map[string]interface{}{"keys": []map[string]string{{
		"kty": "RSA", "use": "sig", "alg": "RS256", "kid": kid,
		"n": base64.RawURLEncoding.EncodeToString(key.N.Bytes()),
		"e": base64.RawURLEncoding.EncodeToString(big.NewInt(int64(key.E)).Bytes()),
	}}})
}

var (
	redirectHost  = regexp.MustCompile(`^[A-Za-z0-9.\-]+(:[0-9]+)?$|^\[::1\](:[0-9]+)?$`)
	privateScheme = regexp.MustCompile(`^[a-z][a-z0-9+\-]*(\.[a-z0-9+\-]+)+$`) // reverse-domain, as RFC 8252 asks
)

func validRedirectURI(raw string) bool {
	u, err := url.Parse(raw)
	if err != nil || len(raw) > 2000 || strings.Contains(raw, "#") || u.User != nil || u.Opaque != "" {
		return false
	}
	switch u.Scheme {
	case "https":
		return redirectHost.MatchString(u.Host)
	case "http":
		ip := net.ParseIP(u.Hostname())
		return redirectHost.MatchString(u.Host) && (u.Hostname() == "localhost" || (ip != nil && ip.IsLoopback()))
	}
	return privateScheme.MatchString(u.Scheme) && (u.Host == "" || redirectHost.MatchString(u.Host))
}

func (s *CloudServer) oidcClientCreate(w http.ResponseWriter, r *http.Request, user string) error {
	var req struct {
		Name         string   `json:"name"`
		RedirectURIs []string `json:"redirect_uris"`
		Confidential bool     `json:"confidential"`
	}
	if err := decodeBody(r, &req); err != nil {
		return err
	}
	if req.Name = strings.TrimSpace(req.Name); req.Name == "" || !plainText(req.Name, 100) {
		return fail(http.StatusBadRequest, "name is required")
	}
	if len(req.RedirectURIs) == 0 || len(req.RedirectURIs) > 10 {
		return fail(http.StatusBadRequest, "1 to 10 redirect_uris are required")
	}
	for _, u := range req.RedirectURIs {
		if !validRedirectURI(u) {
			return fail(http.StatusBadRequest, "redirect_uris must be https, http on this machine, or a reverse-domain app scheme, without a fragment")
		}
	}
	id, err := randomID("app-")
	if err != nil {
		return err
	}
	c := &OIDCClient{ID: id, Owner: user, Name: req.Name, RedirectURIs: req.RedirectURIs, CreatedAt: s.nowFunc().UTC()}
	data := c.view()
	if req.Confidential {
		secret, err := randomToken()
		if err != nil {
			return err
		}
		c.SecretHash = hashToken(secret)
		data["client_secret"], data["confidential"] = secret, true
	}
	if err := s.update(func() error {
		n := 0
		for _, o := range s.oidcClients {
			if o.Owner == user {
				n++
			}
		}
		if n >= maxOIDCClients {
			return fail(http.StatusConflict, "At most %d applications", maxOIDCClients)
		}
		s.oidcClients[id] = c
		return nil
	}, "oidc_clients"); err != nil {
		return err
	}
	return s.reply(w, http.StatusCreated, "Application registered; a client secret is shown only once", data)
}

func (s *CloudServer) oidcClientList(w http.ResponseWriter, r *http.Request, user string) error {
	out := []map[string]interface{}{}
	_ = s.view(func() error {
		for _, id := range sortedKeys(s.oidcClients) {
			if s.oidcClients[id].Owner == user {
				out = append(out, s.oidcClients[id].view())
			}
		}
		return nil
	})
	return s.reply(w, http.StatusOK, "Applications", map[string]interface{}{"clients": out})
}

func (s *CloudServer) oidcClientDelete(w http.ResponseWriter, r *http.Request, user string) error {
	if err := s.update(func() error {
		c := s.oidcClients[r.PathValue("id")]
		if c == nil || c.Owner != user {
			return fail(http.StatusNotFound, "Application not found")
		}
		s.deleteClientLocked(c.ID)
		return nil
	}, "oidc_clients", "oidc_grants"); err != nil {
		return err
	}
	return s.reply(w, http.StatusOK, "Application deleted", nil)
}

func (s *CloudServer) deleteClientLocked(id string) {
	delete(s.oidcClients, id)
	for user := range s.oidcGrants {
		s.dropGrantLocked(user, id)
	}
}

func (s *CloudServer) dropGrantLocked(user, client string) bool {
	_, had := s.oidcGrants[user][client]
	next := map[string]OIDCGrant{}
	for k, v := range s.oidcGrants[user] {
		if k != client {
			next[k] = v
		}
	}
	if s.oidcGrants[user] = next; len(next) == 0 {
		delete(s.oidcGrants, user)
	}
	for k, v := range s.oidc.codes {
		if v.user == user && v.client == client {
			delete(s.oidc.codes, k)
		}
	}
	for k, v := range s.oidc.access {
		if v.user == user && v.client == client {
			delete(s.oidc.access, k)
		}
	}
	return had
}

func (s *CloudServer) oidcGrantList(w http.ResponseWriter, r *http.Request, user string) error {
	out := []map[string]interface{}{}
	_ = s.view(func() error {
		for _, id := range sortedKeys(s.oidcGrants[user]) {
			if c := s.oidcClients[id]; c != nil {
				g := s.oidcGrants[user][id]
				out = append(out, map[string]interface{}{"client_id": id, "name": c.Name, "scopes": g.Scopes, "granted_at": g.At})
			}
		}
		return nil
	})
	return s.reply(w, http.StatusOK, "Applications you signed in to", map[string]interface{}{"grants": out})
}

func (s *CloudServer) oidcGrantRevoke(w http.ResponseWriter, r *http.Request, user string) error {
	if err := s.update(func() error {
		if !s.dropGrantLocked(user, r.PathValue("id")) {
			return fail(http.StatusNotFound, "No access to revoke")
		}
		s.auditLocked(user, "app_access_revoked", r.PathValue("id"))
		return nil
	}, "oidc_grants", "audit"); err != nil {
		return err
	}
	return s.reply(w, http.StatusOK, "Access revoked", nil)
}

type authzRequest struct {
	client                               *OIDCClient
	redirectURI, state, nonce, challenge string
	prompt                               string
	maxAge                               int64
	scopes                               []string
}

// parseAuthz checks an authorization request. When the client or redirect URI is not genuine the error is
// shown here and never sent to the address in the request; later errors go back to the application.
func (s *CloudServer) parseAuthz(v url.Values) (a authzRequest, redirectErr string, err error) {
	s.mu.RLock()
	a.client = s.oidcClients[v.Get("client_id")]
	s.mu.RUnlock()
	if a.client == nil {
		return a, "", fail(http.StatusBadRequest, "Unknown application")
	}
	a.redirectURI = v.Get("redirect_uri")
	if !contains(a.client.RedirectURIs, a.redirectURI) {
		return a, "", fail(http.StatusBadRequest, "The return address is not registered for this application")
	}
	a.state, a.nonce, a.challenge, a.prompt, a.maxAge = v.Get("state"), v.Get("nonce"), v.Get("code_challenge"), v.Get("prompt"), -1
	if v.Get("response_type") != "code" {
		return a, "unsupported_response_type", nil
	}
	if raw, derr := base64.RawURLEncoding.DecodeString(a.challenge); derr != nil || len(raw) != sha256.Size || v.Get("code_challenge_method") != "S256" {
		return a, "invalid_request", nil
	}
	if m := v.Get("max_age"); m != "" {
		if a.maxAge, err = strconv.ParseInt(m, 10, 64); err != nil || a.maxAge < 0 {
			return a, "invalid_request", nil
		}
	}
	for _, sc := range strings.Fields(v.Get("scope")) {
		if (sc == "openid" || sc == "profile" || sc == "email") && !contains(a.scopes, sc) {
			a.scopes = append(a.scopes, sc)
		}
	}
	if !contains(a.scopes, "openid") {
		return a, "invalid_scope", nil
	}
	return a, "", nil
}

func (s *CloudServer) returnURL(a authzRequest, params map[string]string) string {
	u, _ := url.Parse(a.redirectURI)
	q := u.Query()
	for k, v := range params {
		q.Set(k, v)
	}
	if a.state != "" {
		q.Set("state", a.state)
	}
	q.Set("iss", s.issuer)
	u.RawQuery = q.Encode()
	return u.String()
}

func (s *CloudServer) cookieSession(r *http.Request) (string, *ssoSession) {
	c, err := r.Cookie(ssoCookie)
	if err != nil || c.Value == "" {
		return "", nil
	}
	s.mu.RLock()
	defer s.mu.RUnlock()
	ses := s.oidc.sessions[hashToken(c.Value)]
	if ses == nil || !s.nowFunc().Before(ses.expires) || !s.sessionLiveLocked(ses.user, ses.epoch) {
		return "", nil
	}
	cp := *ses
	return c.Value, &cp
}

func (s *CloudServer) sessionLiveLocked(user, epoch string) bool {
	rec, ok := s.users[user]
	return ok && rec.TokenEpoch == epoch
}

func (s *CloudServer) csrfToken(session, client string) string {
	return base64.RawURLEncoding.EncodeToString(hmacSHA256(s.deriveKey("oidc-csrf", session), client))
}

func covers(granted, wanted []string) bool {
	for _, w := range wanted {
		if !contains(granted, w) {
			return false
		}
	}
	return true
}

func (s *CloudServer) authorizeGet(w http.ResponseWriter, r *http.Request) error {
	a, problem, err := s.parseAuthz(r.URL.Query())
	if err != nil {
		return err
	}
	w.Header().Set("Cache-Control", "no-store")
	back := func(params map[string]string) error {
		http.Redirect(w, r, s.returnURL(a, params), http.StatusSeeOther)
		return nil
	}
	if problem != "" {
		return back(map[string]string{"error": problem})
	}
	token, ses := s.cookieSession(r)
	if ses != nil && (a.prompt == "login" || (a.maxAge >= 0 && s.nowFunc().Sub(ses.authTime) > time.Duration(a.maxAge)*time.Second)) {
		ses = nil
	}
	if ses == nil {
		if a.prompt == "none" {
			return back(map[string]string{"error": "login_required"})
		}
		return s.renderSignIn(w, http.StatusOK, a, "", "", "")
	}
	s.mu.RLock()
	allowed := covers(s.oidcGrants[ses.user][a.client.ID].Scopes, a.scopes)
	s.mu.RUnlock()
	if allowed && a.prompt != "consent" {
		code, err := s.issueCode(a, *ses)
		if err != nil {
			return err
		}
		return back(map[string]string{"code": code})
	}
	if a.prompt == "none" {
		return back(map[string]string{"error": "consent_required"})
	}
	return s.renderSignIn(w, http.StatusOK, a, ses.user, s.csrfToken(token, a.client.ID), "")
}

// authorizePost handles the sign-in page, the consent page, and the desktop shell, which already holds a
// bearer token and receives the return address as JSON.
func (s *CloudServer) authorizePost(w http.ResponseWriter, r *http.Request) error {
	r.Body = http.MaxBytesReader(w, r.Body, 64<<10)
	if err := r.ParseForm(); err != nil {
		return fail(http.StatusBadRequest, "Invalid form")
	}
	a, problem, err := s.parseAuthz(r.PostForm)
	if err != nil {
		return err
	}
	w.Header().Set("Cache-Control", "no-store")
	bearer := r.Header.Get("Authorization") != ""
	back := func(params map[string]string) error {
		to := s.returnURL(a, params)
		if bearer {
			return s.reply(w, http.StatusOK, "Continue at redirect_to", map[string]string{"redirect_to": to})
		}
		http.Redirect(w, r, to, http.StatusSeeOther)
		return nil
	}
	if problem != "" {
		return back(map[string]string{"error": problem})
	}
	var ses ssoSession
	token, cookie := s.cookieSession(r)
	switch {
	case bearer:
		claims, _, err := s.authenticate(r)
		if err != nil {
			return fail(http.StatusUnauthorized, "%s", err.Error())
		}
		ses = ssoSession{user: claims.Sub, epoch: claims.Epoch, authTime: time.Unix(claims.IAT, 0)}
	case r.PostForm.Get("csrf") != "":
		if cookie == nil || subtle.ConstantTimeCompare([]byte(r.PostForm.Get("csrf")), []byte(s.csrfToken(token, a.client.ID))) != 1 {
			return s.renderSignIn(w, http.StatusUnauthorized, a, "", "", "Your session ended, sign in again.")
		}
		ses = *cookie
	}
	if r.PostForm.Get("action") == "deny" {
		return back(map[string]string{"error": "access_denied"})
	}
	if ses.user == "" {
		rec, err := s.checkLogin(r, strings.TrimSpace(r.PostForm.Get("username")), r.PostForm.Get("password"), strings.TrimSpace(r.PostForm.Get("totp_code")))
		if err != nil {
			var ae *apiError
			if errors.As(err, &ae) {
				return s.renderSignIn(w, ae.code, a, "", "", ae.msg)
			}
			return err
		}
		now := s.nowFunc()
		ses = ssoSession{user: rec.Username, epoch: rec.TokenEpoch, authTime: now, expires: now.Add(ssoTTL)}
		if err := s.startSession(w, ses); err != nil {
			return err
		}
	}
	if err := s.update(func() error {
		if !s.sessionLiveLocked(ses.user, ses.epoch) || s.oidcClients[a.client.ID] == nil {
			return fail(http.StatusUnauthorized, "The session ended")
		}
		next := map[string]OIDCGrant{}
		for k, v := range s.oidcGrants[ses.user] {
			next[k] = v
		}
		next[a.client.ID] = OIDCGrant{Scopes: a.scopes, At: s.nowFunc().UTC()}
		s.oidcGrants[ses.user] = next
		s.auditLocked(ses.user, "app_sign_in", a.client.ID)
		return nil
	}, "oidc_grants", "audit"); err != nil {
		return err
	}
	code, err := s.issueCode(a, ses)
	if err != nil {
		return err
	}
	return back(map[string]string{"code": code})
}

func (s *CloudServer) startSession(w http.ResponseWriter, ses ssoSession) error {
	token, err := randomToken()
	if err != nil {
		return err
	}
	s.mu.Lock()
	s.oidc.sessions[hashToken(token)] = &ses
	s.mu.Unlock()
	http.SetCookie(w, &http.Cookie{Name: ssoCookie, Value: token, Path: oidcBase, MaxAge: int(ssoTTL.Seconds()),
		HttpOnly: true, Secure: strings.HasPrefix(s.issuer, "https://"), SameSite: http.SameSiteLaxMode})
	return nil
}

func (s *CloudServer) oidcLogout(w http.ResponseWriter, r *http.Request) error {
	if c, err := r.Cookie(ssoCookie); err == nil {
		s.mu.Lock()
		delete(s.oidc.sessions, hashToken(c.Value))
		s.mu.Unlock()
	}
	http.SetCookie(w, &http.Cookie{Name: ssoCookie, Path: oidcBase, MaxAge: -1, HttpOnly: true, SameSite: http.SameSiteLaxMode})
	return s.reply(w, http.StatusOK, "Signed out of single sign-on", nil)
}

func (s *CloudServer) issueCode(a authzRequest, ses ssoSession) (string, error) {
	code, err := randomToken()
	if err != nil {
		return "", err
	}
	c := &authCode{ssoSession: ses, client: a.client.ID, redirectURI: a.redirectURI, challenge: a.challenge, nonce: a.nonce, scopes: a.scopes}
	c.expires = s.nowFunc().Add(authCodeTTL)
	s.mu.Lock()
	s.oidc.codes[hashToken(code)] = c
	s.mu.Unlock()
	return code, nil
}

func oauthError(w http.ResponseWriter, status int, code string) error {
	if status == http.StatusUnauthorized {
		w.Header().Set("WWW-Authenticate", `Basic realm="halal-cloud"`)
	}
	return rawJSON(w, status, map[string]string{"error": code})
}

// tokenClient authenticates the application. Public clients rely on PKCE alone.
func (s *CloudServer) tokenClient(r *http.Request) *OIDCClient {
	id, secret := r.PostForm.Get("client_id"), r.PostForm.Get("client_secret")
	if u, p, ok := r.BasicAuth(); ok {
		var e1, e2 error
		id, e1 = url.QueryUnescape(u)
		secret, e2 = url.QueryUnescape(p)
		if e1 != nil || e2 != nil {
			return nil
		}
	}
	s.mu.RLock()
	c := s.oidcClients[id]
	s.mu.RUnlock()
	if c == nil || (c.SecretHash != "" && subtle.ConstantTimeCompare([]byte(c.SecretHash), []byte(hashToken(secret))) != 1) {
		return nil
	}
	return c
}

func (s *CloudServer) oidcToken(w http.ResponseWriter, r *http.Request) error {
	w.Header().Set("Cache-Control", "no-store")
	r.Body = http.MaxBytesReader(w, r.Body, 64<<10)
	if err := r.ParseForm(); err != nil {
		return oauthError(w, http.StatusBadRequest, "invalid_request")
	}
	client := s.tokenClient(r)
	if client == nil {
		return oauthError(w, http.StatusUnauthorized, "invalid_client")
	}
	if r.PostForm.Get("grant_type") != "authorization_code" {
		return oauthError(w, http.StatusBadRequest, "unsupported_grant_type")
	}
	access, err := randomToken()
	if err != nil {
		return err
	}
	c, rec := s.redeemCode(client.ID, r.PostForm, hashToken(access))
	if c == nil {
		return oauthError(w, http.StatusBadRequest, "invalid_grant")
	}
	now := s.nowFunc()
	claims := s.userClaims(rec, c.scopes)
	claims["iss"], claims["aud"], claims["iat"], claims["exp"], claims["auth_time"] = s.issuer, client.ID, now.Unix(), now.Add(oidcTokenTTL).Unix(), c.authTime.Unix()
	if c.nonce != "" {
		claims["nonce"] = c.nonce
	}
	idToken, err := s.signIDToken(claims)
	if err != nil {
		return err
	}
	return rawJSON(w, http.StatusOK, map[string]interface{}{"access_token": access, "token_type": "Bearer",
		"expires_in": int(oidcTokenTTL.Seconds()), "id_token": idToken, "scope": strings.Join(c.scopes, " ")})
}

// redeemCode accepts a code once. A second use means it leaked, so the token from the first use is revoked too.
func (s *CloudServer) redeemCode(client string, form url.Values, accessHash string) (*authCode, UserRecord) {
	s.mu.Lock()
	defer s.mu.Unlock()
	c := s.oidc.codes[hashToken(form.Get("code"))]
	if c == nil || c.client != client {
		return nil, UserRecord{}
	}
	if c.used {
		delete(s.oidc.access, c.accessHash)
		return nil, UserRecord{}
	}
	c.used = true
	verifier := form.Get("code_verifier")
	sum := sha256.Sum256([]byte(verifier))
	pkce := len(verifier) >= 43 && len(verifier) <= 128 &&
		subtle.ConstantTimeCompare([]byte(base64.RawURLEncoding.EncodeToString(sum[:])), []byte(c.challenge)) == 1
	if !pkce || c.redirectURI != form.Get("redirect_uri") || !s.nowFunc().Before(c.expires) || !s.sessionLiveLocked(c.user, c.epoch) {
		return nil, UserRecord{}
	}
	c.accessHash = accessHash
	c.expires = s.nowFunc().Add(oidcTokenTTL) // remember the used code as long as its token lives
	s.oidc.access[accessHash] = &oidcAccess{user: c.user, epoch: c.epoch, client: client, scopes: c.scopes, expires: c.expires}
	cp := *c
	return &cp, s.users[c.user]
}

func (s *CloudServer) userClaims(rec UserRecord, scopes []string) map[string]interface{} {
	out := map[string]interface{}{"sub": rec.Subject}
	if contains(scopes, "profile") {
		out["preferred_username"] = rec.Username
		for k, v := range map[string]string{"name": rec.Profile.DisplayName, "locale": rec.Profile.Locale, "zoneinfo": rec.Profile.Timezone} {
			if v != "" {
				out[k] = v
			}
		}
	}
	if contains(scopes, "email") && rec.Profile.Email != "" {
		out["email"], out["email_verified"] = rec.Profile.Email, rec.EmailVerified
	}
	return out
}

func (s *CloudServer) signIDToken(claims map[string]interface{}) (string, error) {
	key, kid, err := s.signingKey()
	if err != nil {
		return "", err
	}
	head, err := json.Marshal(map[string]string{"alg": "RS256", "typ": "JWT", "kid": kid})
	if err != nil {
		return "", err
	}
	body, err := json.Marshal(claims)
	if err != nil {
		return "", err
	}
	input := base64.RawURLEncoding.EncodeToString(head) + "." + base64.RawURLEncoding.EncodeToString(body)
	sum := sha256.Sum256([]byte(input))
	sig, err := rsa.SignPKCS1v15(rand.Reader, key, crypto.SHA256, sum[:])
	if err != nil {
		return "", err
	}
	return input + "." + base64.RawURLEncoding.EncodeToString(sig), nil
}

// oidcUserinfo accepts only tokens from the token endpoint; they open nothing else on this server.
func (s *CloudServer) oidcUserinfo(w http.ResponseWriter, r *http.Request) error {
	w.Header().Set("Cache-Control", "no-store")
	token, ok := strings.CutPrefix(r.Header.Get("Authorization"), "Bearer ")
	var claims map[string]interface{}
	s.mu.RLock()
	if t := s.oidc.access[hashToken(token)]; ok && t != nil && s.nowFunc().Before(t.expires) && s.sessionLiveLocked(t.user, t.epoch) {
		claims = s.userClaims(s.users[t.user], t.scopes)
	}
	s.mu.RUnlock()
	if claims == nil {
		w.Header().Set("WWW-Authenticate", `Bearer error="invalid_token"`)
		return rawJSON(w, http.StatusUnauthorized, map[string]string{"error": "invalid_token"})
	}
	return rawJSON(w, http.StatusOK, claims)
}
