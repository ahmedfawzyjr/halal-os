package main

import (
	"context"
	"crypto/ed25519"
	"crypto/subtle"
	"encoding/base32"
	"encoding/base64"
	"encoding/hex"
	"net/http"
	"net/mail"
	"strconv"
	"strings"
	"time"
	"unicode"
)

const (
	audienceEveryone = "everyone"
	audienceAccounts = "accounts" // people in one of my family or organization accounts
	audienceNobody   = "nobody"

	recoveryCodeCount = 10
	maxDevices        = 20
	challengeTTL      = 2 * time.Minute
	emailTokenTTL     = 24 * time.Hour
	loginDomain       = "halal-cloud-login-v1"
)

// Profile is what an account holder says about themselves.
type Profile struct {
	DisplayName string `json:"display_name"`
	Email       string `json:"email"`
	Bio         string `json:"bio"`
	Locale      string `json:"locale"`
	Timezone    string `json:"timezone"`
}

// PrivacySettings are enforced by the handlers, not by clients.
type PrivacySettings struct {
	Discoverable         bool   `json:"discoverable"`           // others may look up my profile
	ShowEmail            bool   `json:"show_email"`             // and see my verified address in it
	AllowMessagesFrom    string `json:"allow_messages_from"`    // direct messages, group chats and calls
	AllowSharesFrom      string `json:"allow_shares_from"`      // files and documents
	AllowInvitesFrom     string `json:"allow_invites_from"`     // family and organization invitations
	MessageRetentionDays int    `json:"message_retention_days"` // 0 keeps messages until deleted
	RequireEncryptedSync bool   `json:"require_encrypted_sync"` // refuse sync payloads that are readable
}

func defaultPrivacy() PrivacySettings {
	return PrivacySettings{AllowMessagesFrom: audienceEveryone, AllowSharesFrom: audienceEveryone, AllowInvitesFrom: audienceEveryone}
}

func (u UserRecord) privacy() PrivacySettings {
	if u.Privacy == nil {
		return defaultPrivacy()
	}
	return *u.Privacy
}

// DeviceKey lets one device log in without a password. Only the public half is known here.
type DeviceKey struct {
	ID        string    `json:"id"`
	Name      string    `json:"name"`
	PublicKey string    `json:"public_key"`
	CreatedAt time.Time `json:"created_at"`
	LastUsed  time.Time `json:"last_used"`
}

// dummyHash makes a login for an unknown user cost as much as one for a real user.
var dummySalt, dummyHash = strings.Repeat("00", pbkdf2SaltLen), strings.Repeat("00", pbkdf2KeyLen)

// checkLogin verifies a password and, when enabled, the second factor, with lockout.
func (s *CloudServer) checkLogin(r *http.Request, username, password, totp string) (UserRecord, error) {
	ok, err := s.guard(r, "login", username)
	if err != nil {
		s.authFailures.Add(1)
		return UserRecord{}, err
	}
	s.mu.RLock()
	rec, exists := s.users[username]
	s.mu.RUnlock()
	if !exists {
		VerifyPassword(password+"x", dummySalt, dummyHash, pbkdf2Iterations)
	}
	if !exists || !VerifyPassword(password, rec.SaltHex, rec.HashHex, rec.Iterations) {
		s.authFailures.Add(1)
		return UserRecord{}, fail(http.StatusUnauthorized, "Invalid username or password")
	}
	if rec.MFAEnabled && !VerifyTOTP(rec.TOTPSecret, totp, s.nowFunc()) {
		s.authFailures.Add(1)
		return UserRecord{}, fail(http.StatusUnauthorized, "Valid TOTP MFA code required")
	}
	ok()
	return rec, nil
}

// confirmPassword re-authenticates a logged-in user before a sensitive change.
func (s *CloudServer) confirmPassword(r *http.Request, user, password, totp string) error {
	_, err := s.checkLogin(r, user, password, totp)
	return err
}

// issueToken signs a session token bound to the account's current token epoch.
func (s *CloudServer) issueToken(rec UserRecord) (map[string]interface{}, error) {
	token, claims, err := signSession(s.jwtSecret, rec.Username, rec.TokenEpoch, s.nowFunc())
	if err != nil {
		return nil, err
	}
	return map[string]interface{}{"token": token, "username": claims.Sub, "expires_at": claims.EXP,
		"expires_in": int(jwtTTL.Seconds()), "mfa_enabled": rec.MFAEnabled}, nil
}

// newAccountKeys gives an account its stable random identifier and its first token epoch.
func newAccountKeys() (subject, epoch string, err error) {
	id, err := randomID("")
	if err != nil {
		return "", "", err
	}
	more, err := randomID("")
	if err != nil {
		return "", "", err
	}
	return id + more[:8], more, nil
}

func (s *CloudServer) profileGet(w http.ResponseWriter, r *http.Request, user string) error {
	s.mu.RLock()
	rec := s.users[user]
	s.mu.RUnlock()
	return s.reply(w, http.StatusOK, "Profile", ownProfile(rec))
}

func ownProfile(rec UserRecord) map[string]interface{} {
	return map[string]interface{}{
		"username": rec.Username, "account_id": rec.Subject, "profile": rec.Profile, "email_verified": rec.EmailVerified,
		"mfa_enabled": rec.MFAEnabled, "recovery_codes_left": len(rec.RecoveryHashes), "devices": len(rec.Devices), "created_at": rec.CreatedAt,
	}
}

func plainText(v string, max int) bool {
	if len(v) > max {
		return false
	}
	for _, c := range v {
		if unicode.IsControl(c) && c != '\n' {
			return false
		}
	}
	return true
}

func validEmail(v string) bool {
	a, err := mail.ParseAddress(v)
	return err == nil && a.Address == v && a.Name == "" && len(v) <= 254 && !strings.ContainsAny(v, "\r\n \t\"<>")
}

// profilePatch changes only the fields that are present.
func (s *CloudServer) profilePatch(w http.ResponseWriter, r *http.Request, user string) error {
	var req struct {
		DisplayName *string `json:"display_name"`
		Email       *string `json:"email"`
		Bio         *string `json:"bio"`
		Locale      *string `json:"locale"`
		Timezone    *string `json:"timezone"`
	}
	if err := decodeBody(r, &req); err != nil {
		return err
	}
	var rec UserRecord
	if err := s.update(func() error {
		rec = s.users[user]
		p := rec.Profile
		for _, f := range []struct {
			src *string
			dst *string
			max int
		}{{req.DisplayName, &p.DisplayName, 100}, {req.Bio, &p.Bio, 2000}, {req.Locale, &p.Locale, 35}, {req.Timezone, &p.Timezone, 64}, {req.Email, &p.Email, 254}} {
			if f.src == nil {
				continue
			}
			v := strings.TrimSpace(*f.src)
			if !plainText(v, f.max) {
				return fail(http.StatusBadRequest, "A profile field is too long or contains control characters")
			}
			*f.dst = v
		}
		if p.Email != "" && !validEmail(p.Email) {
			return fail(http.StatusBadRequest, "email is not a valid address")
		}
		if p.Timezone != "" {
			if _, err := time.LoadLocation(p.Timezone); err != nil {
				return fail(http.StatusBadRequest, "timezone must be an IANA name such as Africa/Cairo")
			}
		}
		if p.Email != rec.Profile.Email {
			rec.EmailVerified, rec.EmailTokenHash = false, ""
		}
		rec.Profile = p
		s.users[user] = rec
		return nil
	}, "users"); err != nil {
		return err
	}
	return s.reply(w, http.StatusOK, "Profile updated", ownProfile(rec))
}

// userLookup shows another account only when its privacy settings or a common account allow it.
func (s *CloudServer) userLookup(w http.ResponseWriter, r *http.Request, user string) error {
	name := r.PathValue("name")
	out := map[string]interface{}{}
	if err := s.view(func() error {
		rec, ok := s.users[name]
		p := rec.privacy()
		if !ok || (name != user && !p.Discoverable && !s.shareAccountLocked(user, name)) {
			return fail(http.StatusNotFound, "User not found")
		}
		out["username"], out["display_name"], out["bio"] = rec.Username, rec.Profile.DisplayName, rec.Profile.Bio
		if p.ShowEmail && rec.EmailVerified {
			out["email"] = rec.Profile.Email
		}
		return nil
	}); err != nil {
		return err
	}
	return s.reply(w, http.StatusOK, "User", out)
}

// setPasswordLocked replaces the password and ends every existing session.
func (s *CloudServer) setPasswordLocked(rec *UserRecord, salt, hash string, iter int, epoch string) {
	rec.SaltHex, rec.HashHex, rec.Iterations, rec.TokenEpoch = salt, hash, iter, epoch
	s.dropSessionsLocked(rec.Username)
}

func (s *CloudServer) passwordChange(w http.ResponseWriter, r *http.Request, user string) error {
	var req struct {
		Password    string `json:"password"`
		TOTPCode    string `json:"totp_code"`
		NewPassword string `json:"new_password"`
	}
	if err := decodeBody(r, &req); err != nil {
		return err
	}
	if len(req.NewPassword) < 8 {
		return fail(http.StatusBadRequest, "new_password must have at least 8 characters")
	}
	if err := s.confirmPassword(r, user, req.Password, req.TOTPCode); err != nil {
		return err
	}
	salt, hash, iter, err := HashPassword(req.NewPassword)
	if err != nil {
		return err
	}
	_, epoch, err := newAccountKeys()
	if err != nil {
		return err
	}
	var rec UserRecord
	if err := s.update(func() error {
		rec = s.users[user]
		s.setPasswordLocked(&rec, salt, hash, iter, epoch)
		s.users[user] = rec
		s.auditLocked(user, "password_changed", "")
		return nil
	}, "users", "audit"); err != nil {
		return err
	}
	data, err := s.issueToken(rec)
	if err != nil {
		return err
	}
	return s.reply(w, http.StatusOK, "Password changed; other sessions were ended", data)
}

var recoveryEncoding = base32.StdEncoding.WithPadding(base32.NoPadding)

func normalizeCode(c string) string {
	return strings.ToUpper(strings.NewReplacer("-", "", " ", "").Replace(c))
}

// recoveryCodes replaces all recovery codes with new ones of 80 random bits each.
func (s *CloudServer) recoveryCodes(w http.ResponseWriter, r *http.Request, user string) error {
	var req struct {
		Password string `json:"password"`
		TOTPCode string `json:"totp_code"`
	}
	if err := decodeBody(r, &req); err != nil {
		return err
	}
	if err := s.confirmPassword(r, user, req.Password, req.TOTPCode); err != nil {
		return err
	}
	codes, hashes := []string{}, []string{}
	for i := 0; i < recoveryCodeCount; i++ {
		b, err := randomBytes(10)
		if err != nil {
			return err
		}
		c := recoveryEncoding.EncodeToString(b)
		codes = append(codes, c[:4]+"-"+c[4:8]+"-"+c[8:12]+"-"+c[12:])
		hashes = append(hashes, hashToken(c))
	}
	if err := s.update(func() error {
		rec := s.users[user]
		rec.RecoveryHashes = hashes
		s.users[user] = rec
		s.auditLocked(user, "recovery_codes_created", "")
		return nil
	}, "users", "audit"); err != nil {
		return err
	}
	return s.reply(w, http.StatusCreated, "Write these codes down; they are shown only once", map[string]interface{}{"codes": codes})
}

func takeCode(hashes []string, code string) ([]string, bool) {
	want := []byte(hashToken(normalizeCode(code)))
	left, found := []string{}, false
	for _, h := range hashes {
		if subtle.ConstantTimeCompare([]byte(h), want) == 1 {
			found = true
		} else {
			left = append(left, h)
		}
	}
	return left, found
}

// accountRecover sets a new password with a recovery code. Turning off a lost second factor costs a second code.
func (s *CloudServer) accountRecover(w http.ResponseWriter, r *http.Request) error {
	var req struct {
		Username    string `json:"username"`
		Code        string `json:"code"`
		NewPassword string `json:"new_password"`
		DisableMFA  bool   `json:"disable_mfa"`
		SecondCode  string `json:"second_code"`
	}
	if err := decodeBody(r, &req); err != nil {
		return err
	}
	if len(req.NewPassword) < 8 {
		return fail(http.StatusBadRequest, "new_password must have at least 8 characters")
	}
	req.Username = strings.TrimSpace(req.Username)
	ok, err := s.guard(r, "recovery", req.Username)
	if err != nil {
		return err
	}
	salt, hash, iter, err := HashPassword(req.NewPassword)
	if err != nil {
		return err
	}
	_, epoch, err := newAccountKeys()
	if err != nil {
		return err
	}
	var rec UserRecord
	if err := s.update(func() error {
		rec = s.users[req.Username]
		left, valid := takeCode(rec.RecoveryHashes, req.Code)
		if valid && req.DisableMFA {
			left, valid = takeCode(left, req.SecondCode)
		}
		if !valid {
			return fail(http.StatusUnauthorized, "Recovery failed: check the username and the code")
		}
		rec.RecoveryHashes = left
		if req.DisableMFA {
			rec.MFAEnabled, rec.TOTPSecret, rec.TOTPSecretPending = false, "", ""
		}
		rec.Devices = nil // whoever had access before must not keep it
		s.setPasswordLocked(&rec, salt, hash, iter, epoch)
		s.users[req.Username] = rec
		s.auditLocked(req.Username, "account_recovered", "")
		return nil
	}, "users", "audit"); err != nil {
		return err
	}
	ok()
	login := "login:" + hashToken(req.Username)
	s.limiter.clear(login, login+"@"+clientIP(r))
	return s.reply(w, http.StatusOK, "Password replaced; sessions and device keys were removed. Log in with the new password.",
		map[string]interface{}{"recovery_codes_left": len(rec.RecoveryHashes), "mfa_enabled": rec.MFAEnabled})
}

func (d DeviceKey) view() map[string]interface{} {
	return map[string]interface{}{"id": d.ID, "name": d.Name, "created_at": d.CreatedAt, "last_used": d.LastUsed}
}

func (s *CloudServer) deviceAdd(w http.ResponseWriter, r *http.Request, user string) error {
	var req struct {
		Name      string `json:"name"`
		PublicKey string `json:"public_key"`
		Password  string `json:"password"`
		TOTPCode  string `json:"totp_code"`
	}
	if err := decodeBody(r, &req); err != nil {
		return err
	}
	pub, err := base64.StdEncoding.DecodeString(req.PublicKey)
	if err != nil || len(pub) != ed25519.PublicKeySize {
		return fail(http.StatusBadRequest, "public_key must be a base64 Ed25519 key")
	}
	if req.Name = strings.TrimSpace(req.Name); req.Name == "" || !plainText(req.Name, 100) {
		return fail(http.StatusBadRequest, "name is required")
	}
	if err := s.confirmPassword(r, user, req.Password, req.TOTPCode); err != nil {
		return err
	}
	id, err := randomID("k-")
	if err != nil {
		return err
	}
	d := DeviceKey{ID: id, Name: req.Name, PublicKey: base64.StdEncoding.EncodeToString(pub), CreatedAt: s.nowFunc().UTC()}
	if err := s.update(func() error {
		rec := s.users[user]
		if len(rec.Devices) >= maxDevices {
			return fail(http.StatusConflict, "At most %d devices can be registered", maxDevices)
		}
		rec.Devices = append(append([]DeviceKey(nil), rec.Devices...), d)
		s.users[user] = rec
		s.auditLocked(user, "device_added", d.Name)
		return nil
	}, "users", "audit"); err != nil {
		return err
	}
	return s.reply(w, http.StatusCreated, "Device registered", d.view())
}

func (s *CloudServer) deviceList(w http.ResponseWriter, r *http.Request, user string) error {
	s.mu.RLock()
	devs := s.users[user].Devices
	s.mu.RUnlock()
	out := []map[string]interface{}{}
	for _, d := range devs {
		out = append(out, d.view())
	}
	return s.reply(w, http.StatusOK, "Devices", map[string]interface{}{"devices": out})
}

func (s *CloudServer) deviceDelete(w http.ResponseWriter, r *http.Request, user string) error {
	if err := s.update(func() error {
		rec := s.users[user]
		left := []DeviceKey{}
		for _, d := range rec.Devices {
			if d.ID != r.PathValue("id") {
				left = append(left, d)
			}
		}
		if len(left) == len(rec.Devices) {
			return fail(http.StatusNotFound, "Device not found")
		}
		rec.Devices = left
		s.users[user] = rec
		s.auditLocked(user, "device_removed", r.PathValue("id"))
		return nil
	}, "users", "audit"); err != nil {
		return err
	}
	return s.reply(w, http.StatusOK, "Device removed", nil)
}

func (s *CloudServer) challengeMAC(id, expires, username string) string {
	return hex.EncodeToString(hmacSHA256(s.deriveKey("login-challenge", username), id+"."+expires))
}

func signPayload(challengeID, username string) string {
	return strings.Join([]string{loginDomain, challengeID, username}, "\n")
}

// passwordlessChallenge answers the same way whether or not the user exists. The challenge carries its own
// expiry and MAC, so asking for many of them costs the server no memory.
func (s *CloudServer) passwordlessChallenge(w http.ResponseWriter, r *http.Request) error {
	var req struct {
		Username string `json:"username"`
	}
	if err := decodeBody(r, &req); err != nil {
		return err
	}
	if req.Username = strings.TrimSpace(req.Username); req.Username == "" || len(req.Username) > 256 {
		return fail(http.StatusBadRequest, "username is required")
	}
	id, err := randomID("")
	if err != nil {
		return err
	}
	expires := s.nowFunc().Add(challengeTTL).UTC()
	exp := strconv.FormatInt(expires.Unix(), 10)
	challenge := id + "." + exp + "." + s.challengeMAC(id, exp, req.Username)
	return s.reply(w, http.StatusOK, "Sign sign_payload with the device key", map[string]interface{}{
		"challenge_id": challenge, "sign_payload": signPayload(challenge, req.Username), "expires_at": expires})
}

// useChallenge accepts a genuine, unexpired challenge exactly once, whatever the outcome of the login.
func (s *CloudServer) useChallenge(challenge, username string) bool {
	parts := strings.Split(challenge, ".")
	if len(parts) != 3 || subtle.ConstantTimeCompare([]byte(parts[2]), []byte(s.challengeMAC(parts[0], parts[1], username))) != 1 {
		return false
	}
	exp, err := strconv.ParseInt(parts[1], 10, 64)
	if err != nil || s.nowFunc().Unix() >= exp {
		return false
	}
	s.mu.Lock()
	defer s.mu.Unlock()
	if _, used := s.usedChallenges[parts[0]]; used {
		return false
	}
	s.usedChallenges[parts[0]] = time.Unix(exp, 0)
	return true
}

func (s *CloudServer) passwordlessLogin(w http.ResponseWriter, r *http.Request) error {
	var req struct {
		Username    string `json:"username"`
		ChallengeID string `json:"challenge_id"`
		DeviceID    string `json:"device_id"`
		Signature   string `json:"signature"`
		TOTPCode    string `json:"totp_code"`
	}
	if err := decodeBody(r, &req); err != nil {
		return err
	}
	req.Username = strings.TrimSpace(req.Username)
	denied := fail(http.StatusUnauthorized, "Passwordless login failed")
	if !s.useChallenge(req.ChallengeID, req.Username) {
		s.authFailures.Add(1)
		return denied
	}
	s.mu.RLock()
	rec := s.users[req.Username]
	s.mu.RUnlock()
	ok, err := s.guard(r, "login", req.Username)
	if err != nil {
		return err
	}
	sig, _ := base64.StdEncoding.DecodeString(req.Signature)
	valid := false
	for _, d := range rec.Devices {
		if pub, err := base64.StdEncoding.DecodeString(d.PublicKey); err == nil && d.ID == req.DeviceID && len(pub) == ed25519.PublicKeySize {
			valid = ed25519.Verify(pub, []byte(signPayload(req.ChallengeID, req.Username)), sig)
		}
	}
	if !valid {
		s.authFailures.Add(1)
		return denied
	}
	if rec.MFAEnabled && !VerifyTOTP(rec.TOTPSecret, req.TOTPCode, s.nowFunc()) {
		s.authFailures.Add(1)
		return fail(http.StatusUnauthorized, "Valid TOTP MFA code required")
	}
	ok()
	if err := s.update(func() error {
		rec = s.users[req.Username]
		devs, still := append([]DeviceKey(nil), rec.Devices...), false
		for i := range devs {
			if devs[i].ID == req.DeviceID {
				devs[i].LastUsed, still = s.nowFunc().UTC(), true
			}
		}
		if !still {
			return denied
		}
		rec.Devices = devs
		s.users[req.Username] = rec
		s.auditLocked(req.Username, "login", "device "+req.DeviceID)
		return nil
	}, "users", "audit"); err != nil {
		return err
	}
	data, err := s.issueToken(rec)
	if err != nil {
		return err
	}
	return s.reply(w, http.StatusOK, "Authentication successful", data)
}

// emailVerifyRequest sends a token to the profile address. It reports failure when no mail left the server.
func (s *CloudServer) emailVerifyRequest(w http.ResponseWriter, r *http.Request, user string) error {
	s.mu.RLock()
	rec := s.users[user]
	s.mu.RUnlock()
	if rec.Profile.Email == "" {
		return fail(http.StatusBadRequest, "Set an email address in the profile first")
	}
	if rec.EmailVerified {
		return fail(http.StatusConflict, "This address is already verified")
	}
	if s.mailer == nil {
		return failData(http.StatusServiceUnavailable, map[string]bool{"delivered": false}, "No mail server is configured, so the verification mail was not sent")
	}
	if err := s.limiter.take("email:"+hashToken(user), 5); err != nil {
		return err
	}
	token, err := randomToken()
	if err != nil {
		return err
	}
	if err := s.update(func() error {
		u := s.users[user]
		u.EmailTokenHash, u.EmailTokenExpires = hashToken(token), s.nowFunc().Add(emailTokenTTL).UTC()
		s.users[user] = u
		return nil
	}, "users"); err != nil {
		return err
	}
	ctx, cancel := context.WithTimeout(r.Context(), 30*time.Second)
	defer cancel()
	body := "Assalamu alaikum,\n\nUse this code to verify your e-mail address for Halal Cloud:\n\n" + token +
		"\n\nIt is valid for 24 hours. If you did not ask for it, ignore this message.\n"
	if err := s.mailer.Send(ctx, rec.Profile.Email, "Verify your e-mail address", body); err != nil {
		logMailFailure(err)
		return failData(http.StatusBadGateway, map[string]bool{"delivered": false}, "The mail server did not accept the verification mail")
	}
	return s.reply(w, http.StatusAccepted, "Verification mail handed to the mail server", map[string]bool{"delivered": true})
}

func (s *CloudServer) emailVerifyConfirm(w http.ResponseWriter, r *http.Request, user string) error {
	var req struct {
		Token string `json:"token"`
	}
	if err := decodeBody(r, &req); err != nil {
		return err
	}
	ok, err := s.guard(r, "email-token", user)
	if err != nil {
		return err
	}
	if err := s.update(func() error {
		u := s.users[user]
		match := subtle.ConstantTimeCompare([]byte(u.EmailTokenHash), []byte(hashToken(strings.TrimSpace(req.Token)))) == 1
		if !match || !s.nowFunc().Before(u.EmailTokenExpires) {
			return fail(http.StatusUnauthorized, "The verification token is wrong or has expired")
		}
		u.EmailVerified, u.EmailTokenHash, u.EmailTokenExpires = true, "", time.Time{}
		s.users[user] = u
		s.auditLocked(user, "email_verified", "")
		return nil
	}, "users", "audit"); err != nil {
		return err
	}
	ok()
	return s.reply(w, http.StatusOK, "E-mail address verified", map[string]bool{"email_verified": true})
}
