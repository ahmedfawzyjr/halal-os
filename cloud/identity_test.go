package main

import (
	"bufio"
	"bytes"
	"context"
	"crypto/ed25519"
	"encoding/base64"
	"errors"
	"net"
	"os"
	"strings"
	"testing"
	"time"
)

func TestProfile(t *testing.T) {
	c := startCloud(t)
	a, b := c.user("aisha"), c.user("bilal")
	a.want(200, "PATCH", "/api/v1/profile", m{"display_name": "Aisha", "email": "aisha@example.org", "timezone": "Africa/Cairo"})
	got := a.want(200, "PATCH", "/api/v1/profile", m{"bio": "Student"})
	if p := got.obj("profile"); p.str("display_name") != "Aisha" || p.str("bio") != "Student" || got["email_verified"] != false {
		t.Fatalf("partial update: %v", got)
	}
	for _, bad := range []m{{"email": "x"}, {"email": "a@b.c\r\nBcc: x@y.z"}, {"timezone": "Mars/Base"}, {"display_name": strings.Repeat("x", 101)}, {"bio": "a\x00b"}} {
		a.want(400, "PATCH", "/api/v1/profile", bad)
	}
	if p := b.want(200, "GET", "/api/v1/profile", nil); p.str("username") != "bilal" {
		t.Fatalf("bilal got %v", p)
	}
}

func TestPasswordChangeEndsSessions(t *testing.T) {
	c := startCloud(t)
	a := c.user("aisha")
	a.want(401, "POST", "/api/v1/auth/password", m{"password": "wrong", "new_password": "NewPassword1!"})
	a.want(400, "POST", "/api/v1/auth/password", m{"password": testPassword, "new_password": "short"})
	fresh := a.want(200, "POST", "/api/v1/auth/password", m{"password": testPassword, "new_password": "NewPassword1!"}).str("token")
	a.want(401, "GET", "/api/v1/profile", nil)
	a.token = fresh
	a.want(200, "GET", "/api/v1/profile", nil)
	c.anon().want(401, "POST", "/api/v1/auth/login", m{"username": "aisha", "password": testPassword})
}

func TestLoginLockout(t *testing.T) {
	c := startCloud(t)
	c.user("aisha")
	c.user("bilal")
	for i := 0; i < 10; i++ {
		c.anon().want(401, "POST", "/api/v1/auth/login", m{"username": "aisha", "password": "guess"})
	}
	c.anon().want(429, "POST", "/api/v1/auth/login", m{"username": "aisha", "password": testPassword})
	c.anon().want(200, "POST", "/api/v1/auth/login", m{"username": "bilal", "password": testPassword})
	c.clock.advance(attemptWindow + time.Second)
	c.anon().want(200, "POST", "/api/v1/auth/login", m{"username": "aisha", "password": testPassword})
}

func TestAccountRecovery(t *testing.T) {
	c := startCloud(t)
	a := c.user("aisha")
	c.user("bilal")
	secret := a.want(200, "POST", "/api/v1/auth/mfa/setup", nil).str("secret")
	totp, _ := GenerateTOTP(secret, c.clock.now().Unix())
	a.want(200, "POST", "/api/v1/auth/mfa/verify", m{"code": totp})
	a.want(401, "POST", "/api/v1/auth/recovery/codes", m{"password": testPassword})
	list := a.want(201, "POST", "/api/v1/auth/recovery/codes", m{"password": testPassword, "totp_code": totp})
	var codes []string
	for _, v := range list["codes"].([]interface{}) {
		codes = append(codes, v.(string))
	}
	if len(codes) != recoveryCodeCount {
		t.Fatalf("codes: %v", codes)
	}
	raw, _ := os.ReadFile(c.srv.usersPath())
	if bytes.Contains(raw, []byte(codes[0])) || bytes.Contains(raw, []byte(normalizeCode(codes[0]))) {
		t.Fatal("recovery codes are stored in clear")
	}
	rec := func(code int, body m) result {
		t.Helper()
		return c.anon().want(code, "POST", "/api/v1/auth/recovery", body)
	}
	rec(401, m{"username": "bilal", "code": codes[0], "new_password": "Recovered123!"})
	rec(401, m{"username": "aisha", "code": "AAAA-AAAA-AAAA-AAAA", "new_password": "Recovered123!"})
	rec(401, m{"username": "aisha", "code": "", "new_password": "Recovered123!"})
	r := rec(200, m{"username": "aisha", "code": strings.ToLower(codes[0]), "new_password": "Recovered123!"})
	if r.num("recovery_codes_left") != 9 || r["mfa_enabled"] != true {
		t.Fatalf("recovery: %v", r)
	}
	a.want(401, "GET", "/api/v1/profile", nil) // the old session is over
	rec(401, m{"username": "aisha", "code": codes[0], "new_password": "Another12345!"})
	c.anon().want(401, "POST", "/api/v1/auth/login", m{"username": "aisha", "password": "Recovered123!"}) // MFA still guards
	// Losing the authenticator too costs a second, different code.
	rec(401, m{"username": "aisha", "code": codes[1], "second_code": codes[1], "disable_mfa": true, "new_password": "Recovered456!"})
	rec(200, m{"username": "aisha", "code": codes[1], "second_code": codes[2], "disable_mfa": true, "new_password": "Recovered456!"})
	c.anon().want(200, "POST", "/api/v1/auth/login", m{"username": "aisha", "password": "Recovered456!"})
	// Guessing is limited.
	last := 0
	for i := 0; i < 11; i++ {
		last, _, _ = c.anon().call("POST", "/api/v1/auth/recovery", m{"username": "aisha", "code": "BBBB", "new_password": "Recovered456!"})
	}
	if last != 429 {
		t.Fatalf("recovery guessing is not limited: %d", last)
	}
}

func TestPasswordlessLogin(t *testing.T) {
	c := startCloud(t)
	a, b := c.user("aisha"), c.user("bilal")
	pub, priv, _ := ed25519.GenerateKey(nil)
	_, otherPriv, _ := ed25519.GenerateKey(nil)
	key := base64.StdEncoding.EncodeToString(pub)
	a.want(401, "POST", "/api/v1/auth/devices", m{"name": "laptop", "public_key": key, "password": "stolen token only"})
	a.want(400, "POST", "/api/v1/auth/devices", m{"name": "laptop", "public_key": "AAAA", "password": testPassword})
	dev := a.want(201, "POST", "/api/v1/auth/devices", m{"name": "laptop", "public_key": key, "password": testPassword}).str("id")

	challenge := func(user string) result {
		return c.anon().want(200, "POST", "/api/v1/auth/passwordless/challenge", m{"username": user})
	}
	login := func(code int, user string, ch result, k ed25519.PrivateKey) result {
		t.Helper()
		sig := ed25519.Sign(k, []byte(ch.str("sign_payload")))
		return c.anon().want(code, "POST", "/api/v1/auth/passwordless/login", m{"username": user, "challenge_id": ch.str("challenge_id"), "device_id": dev, "signature": base64.StdEncoding.EncodeToString(sig)})
	}
	ch := challenge("aisha")
	tok := login(200, "aisha", ch, priv).str("token")
	if p := (&account{c: c, token: tok}).want(200, "GET", "/api/v1/profile", nil); p.str("username") != "aisha" {
		t.Fatalf("logged in as %v", p)
	}
	login(401, "aisha", ch, priv) // replay
	ch = challenge("aisha")
	login(401, "aisha", ch, otherPriv)
	login(401, "aisha", ch, priv) // a failed attempt uses the challenge up
	login(401, "bilal", challenge("bilal"), priv)
	login(401, "bilal", challenge("aisha"), priv)
	ch = challenge("aisha")
	c.clock.advance(challengeTTL + time.Second)
	login(401, "aisha", ch, priv)
	forged := challenge("aisha")
	parts := strings.Split(forged.str("challenge_id"), ".")
	parts[1] = "99999999999"
	forged["challenge_id"] = strings.Join(parts, ".")
	forged["sign_payload"] = signPayload(forged.str("challenge_id"), "aisha")
	login(401, "aisha", forged, priv)
	if x, y := challenge("aisha"), challenge("nobody-here"); len(x) != len(y) || len(x.str("challenge_id")) != len(y.str("challenge_id")) {
		t.Fatal("the challenge tells whether a user exists")
	}
	b.want(404, "DELETE", "/api/v1/auth/devices/"+dev, nil)
	if l := b.want(200, "GET", "/api/v1/auth/devices", nil).list("devices"); len(l) != 0 {
		t.Fatalf("bilal sees %v", l)
	}
	a.want(200, "DELETE", "/api/v1/auth/devices/"+dev, nil)
	login(401, "aisha", challenge("aisha"), priv)
}

type memMailer struct {
	to, body string
	err      error
}

func (m *memMailer) Send(_ context.Context, to, _, body string) error {
	if m.err == nil {
		m.to, m.body = to, body
	}
	return m.err
}

func tokenIn(body string) string {
	for _, l := range strings.Split(body, "\n") {
		if l = strings.TrimSpace(l); len(l) == 43 {
			return l
		}
	}
	return ""
}

func TestEmailVerification(t *testing.T) {
	c := startCloud(t)
	a, b := c.user("aisha"), c.user("bilal")
	a.want(400, "POST", "/api/v1/auth/email/request", nil)
	a.want(200, "PATCH", "/api/v1/profile", m{"email": "aisha@example.org"})
	// Without a mail server the answer is a clear failure, without the token.
	resp, out := a.raw("POST", "/api/v1/auth/email/request", nil)
	if resp.StatusCode != 503 || !strings.Contains(string(out), `"delivered":false`) || tokenIn(strings.ReplaceAll(string(out), `"`, "\n")) != "" {
		t.Fatalf("no mailer: %d %s", resp.StatusCode, out)
	}
	mail := &memMailer{err: errors.New("550 no")}
	c.srv.mailer = mail
	a.want(502, "POST", "/api/v1/auth/email/request", nil)
	mail.err = nil
	a.want(202, "POST", "/api/v1/auth/email/request", nil)
	tok := tokenIn(mail.body)
	if mail.to != "aisha@example.org" || tok == "" {
		t.Fatalf("mail: %+v", mail)
	}
	if raw, _ := os.ReadFile(c.srv.usersPath()); bytes.Contains(raw, []byte(tok)) {
		t.Fatal("the token is stored in clear")
	}
	b.want(401, "POST", "/api/v1/auth/email/verify", m{"token": tok})
	a.want(401, "POST", "/api/v1/auth/email/verify", m{"token": "wrong"})
	a.want(401, "POST", "/api/v1/auth/email/verify", m{"token": ""})
	a.want(200, "POST", "/api/v1/auth/email/verify", m{"token": tok})
	if p := a.want(200, "GET", "/api/v1/profile", nil); p["email_verified"] != true {
		t.Fatalf("profile: %v", p)
	}
	a.want(401, "POST", "/api/v1/auth/email/verify", m{"token": tok}) // single use
	// A new address starts unverified, and an old token does not verify it.
	a.want(200, "PATCH", "/api/v1/profile", m{"email": "new@example.org"})
	a.want(202, "POST", "/api/v1/auth/email/request", nil)
	stale := tokenIn(mail.body)
	a.want(200, "PATCH", "/api/v1/profile", m{"email": "other@example.org"})
	a.want(401, "POST", "/api/v1/auth/email/verify", m{"token": stale})
	a.want(202, "POST", "/api/v1/auth/email/request", nil)
	c.clock.advance(emailTokenTTL + time.Second)
	a.want(401, "POST", "/api/v1/auth/email/verify", m{"token": tokenIn(mail.body)})
}

// TestSMTPMailer talks to a small SMTP server over a real connection.
func TestSMTPMailer(t *testing.T) {
	l, err := net.Listen("tcp", "127.0.0.1:0")
	if err != nil {
		t.Fatal(err)
	}
	defer l.Close()
	got := make(chan []string, 2)
	go func() {
		for {
			conn, err := l.Accept()
			if err != nil {
				return
			}
			r, lines, data := bufio.NewReader(conn), []string{}, false
			say := func(s string) { _, _ = conn.Write([]byte(s + "\r\n")) }
			say("220 test")
			for {
				line, err := r.ReadString('\n')
				if err != nil {
					break
				}
				line = strings.TrimRight(line, "\r\n")
				lines = append(lines, line)
				switch {
				case data && line == ".":
					data = false
					say("250 queued")
				case data:
				case strings.HasPrefix(line, "RCPT TO:<refused@"):
					say("550 no such user")
				case line == "DATA":
					data = true
					say("354 go")
				case line == "QUIT":
					say("221 bye")
				default:
					say("250 ok")
				}
			}
			got <- lines
		}
	}()
	t.Setenv("HALAL_SMTP_ADDR", l.Addr().String())
	t.Setenv("HALAL_SMTP_FROM", "cloud@example.org")
	mail, err := mailerFromEnv()
	if err != nil {
		t.Fatal(err)
	}
	ctx, cancel := context.WithTimeout(context.Background(), 5*time.Second)
	defer cancel()
	if err := mail.Send(ctx, "aisha@example.org", "Subject", "token-goes-here"); err != nil {
		t.Fatal(err)
	}
	all := strings.Join(<-got, "\n")
	if !strings.Contains(all, "RCPT TO:<aisha@example.org>") || !strings.Contains(all, base64.StdEncoding.EncodeToString([]byte("token-goes-here"))) {
		t.Fatalf("server received:\n%s", all)
	}
	if err := mail.Send(ctx, "refused@example.org", "s", "b"); err == nil {
		t.Fatal("a refused recipient was reported as delivered")
	}
	if err := mail.Send(ctx, "a@b.c>\r\nDATA", "s", "b"); err == nil {
		t.Fatal("header injection accepted")
	}
	t.Setenv("HALAL_SMTP_FROM", "")
	if _, err := mailerFromEnv(); err == nil {
		t.Fatal("incomplete mail settings must be reported at start-up")
	}
}
