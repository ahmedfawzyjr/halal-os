package main

import (
	"crypto"
	"crypto/rsa"
	"crypto/sha256"
	"encoding/base64"
	"encoding/json"
	"io"
	"math/big"
	"net/http"
	"net/http/cookiejar"
	"net/url"
	"regexp"
	"strings"
	"testing"
	"time"
)

// browser follows the sign-in the way a real one would: cookies, form posts, and no automatic redirects.
type browser struct {
	t *testing.T
	c *cloud
	h *http.Client
}

func newBrowser(t *testing.T, c *cloud) *browser {
	jar, _ := cookiejar.New(nil)
	return &browser{t: t, c: c, h: &http.Client{Jar: jar, CheckRedirect: func(*http.Request, []*http.Request) error { return http.ErrUseLastResponse }}}
}

func (b *browser) do(req *http.Request) (int, string, url.Values) {
	b.t.Helper()
	resp, err := b.h.Do(req)
	if err != nil {
		b.t.Fatal(err)
	}
	defer resp.Body.Close()
	body, _ := io.ReadAll(resp.Body)
	loc, _ := url.Parse(resp.Header.Get("Location"))
	return resp.StatusCode, string(body), loc.Query()
}

func (b *browser) open(q url.Values) (int, string, url.Values) {
	b.t.Helper()
	req, _ := http.NewRequest("GET", b.c.url+oidcBase+"authorize?"+q.Encode(), nil)
	return b.do(req)
}

var hiddenField = regexp.MustCompile(`<input type="hidden" name="([^"]+)" value="([^"]*)">`)

// submit fills in the form on a page exactly as it was served.
func (b *browser) submit(page string, fields map[string]string) (int, string, url.Values) {
	b.t.Helper()
	f := url.Values{}
	for _, x := range hiddenField.FindAllStringSubmatch(page, -1) {
		f.Set(x[1], strings.NewReplacer("&#43;", "+", "&amp;", "&", "&#34;", `"`, "&#39;", "'", "&lt;", "<", "&gt;", ">").Replace(x[2]))
	}
	for k, v := range fields {
		f.Set(k, v)
	}
	req, _ := http.NewRequest("POST", b.c.url+oidcBase+"authorize", strings.NewReader(f.Encode()))
	req.Header.Set("Content-Type", "application/x-www-form-urlencoded")
	req.Header.Set("Origin", b.c.url)
	return b.do(req)
}

func (c *cloud) token(form url.Values, basicUser, basicPass string) (int, result) {
	c.t.Helper()
	req, _ := http.NewRequest("POST", c.url+oidcBase+"token", strings.NewReader(form.Encode()))
	req.Header.Set("Content-Type", "application/x-www-form-urlencoded")
	if basicUser != "" {
		req.SetBasicAuth(basicUser, basicPass)
	}
	resp, err := http.DefaultClient.Do(req)
	if err != nil {
		c.t.Fatal(err)
	}
	defer resp.Body.Close()
	var out result
	_ = json.NewDecoder(resp.Body).Decode(&out)
	return resp.StatusCode, out
}

func (c *cloud) getJSON(u, bearer string) (int, result) {
	c.t.Helper()
	req, _ := http.NewRequest("GET", u, nil)
	if bearer != "" {
		req.Header.Set("Authorization", "Bearer "+bearer)
	}
	resp, err := http.DefaultClient.Do(req)
	if err != nil {
		c.t.Fatal(err)
	}
	defer resp.Body.Close()
	var out result
	_ = json.NewDecoder(resp.Body).Decode(&out)
	return resp.StatusCode, out
}

const verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk" // from RFC 7636, appendix B

func authzQuery(client, redirect string) url.Values {
	return url.Values{"response_type": {"code"}, "client_id": {client}, "redirect_uri": {redirect}, "scope": {"openid profile email"},
		"state": {"st&1"}, "nonce": {"n-1"}, "code_challenge": {"E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"}, "code_challenge_method": {"S256"}}
}

func TestSingleSignOn(t *testing.T) {
	c := startCloud(t)
	// The sign-in page's own origin is the issuer; the server must accept its form.
	t.Setenv("HALAL_CLOUD_ISSUER", c.url)
	a, other := c.user("aisha"), c.user("bilal")
	a.want(200, "PATCH", "/api/v1/profile", m{"display_name": "Aisha", "email": "aisha@example.org"})
	const cb, cb2 = "https://app.example/cb?tenant=1", "http://127.0.0.1:9999/cb"
	for _, bad := range []string{"http://app.example/cb", "https://app.example/cb#frag", "javascript:alert(1)", "https://user@app.example/", "myapp:/cb", "https://a.example;evil/cb", ""} {
		other.want(400, "POST", "/api/v1/oidc/clients", m{"name": "x", "redirect_uris": []string{bad}})
	}
	pubApp := other.want(201, "POST", "/api/v1/oidc/clients", m{"name": "Masjid <App>", "redirect_uris": []string{cb}}).str("client_id")
	conf := other.want(201, "POST", "/api/v1/oidc/clients", m{"name": "Server App", "redirect_uris": []string{cb2}, "confidential": true})
	a.want(404, "DELETE", "/api/v1/oidc/clients/"+pubApp, nil)

	_, disc := c.getJSON(c.url+"/.well-known/openid-configuration", "")
	if disc.str("issuer") != c.url || disc.str("token_endpoint") != c.url+oidcBase+"token" {
		t.Fatalf("discovery: %v", disc)
	}

	b := newBrowser(t, c)
	// A forged return address never receives anything, not even an error.
	for _, bad := range []string{"https://evil.example/cb", cb + "&x=1", "https://app.example/cb", ""} {
		q := authzQuery(pubApp, bad)
		if code, _, loc := b.open(q); code != 400 || len(loc) != 0 {
			t.Fatalf("redirect_uri %q: %d %v", bad, code, loc)
		}
	}
	for k, v := range map[string]string{"code_challenge": "", "code_challenge_method": "plain", "response_type": "token", "scope": "profile"} {
		q := authzQuery(pubApp, cb)
		q.Set(k, v)
		if code, _, loc := b.open(q); code != 303 || loc.Get("error") == "" || loc.Get("code") != "" || loc.Get("state") != "st&1" {
			t.Fatalf("%s=%q: %d %v", k, v, code, loc)
		}
	}
	q := authzQuery(pubApp, cb)
	q.Set("prompt", "none")
	if _, _, loc := b.open(q); loc.Get("error") != "login_required" {
		t.Fatalf("prompt=none: %v", loc)
	}

	code, page, _ := b.open(authzQuery(pubApp, cb))
	if code != 200 || !strings.Contains(page, `name="password"`) || strings.Contains(page, "<App>") {
		t.Fatalf("sign-in page: %d\n%s", code, page)
	}
	if code, page, _ := b.submit(page, map[string]string{"username": "aisha", "password": "wrong", "action": "allow"}); code != 401 || !strings.Contains(page, `role="alert"`) {
		t.Fatalf("wrong password: %d", code)
	}
	if code, _, loc := b.submit(page, map[string]string{"action": "deny"}); code != 303 || loc.Get("error") != "access_denied" {
		t.Fatalf("deny: %d %v", code, loc)
	}
	code, _, loc := b.submit(page, map[string]string{"username": "aisha", "password": testPassword, "action": "allow"})
	if code != 303 || loc.Get("code") == "" || loc.Get("state") != "st&1" || loc.Get("tenant") != "1" || loc.Get("iss") != c.url {
		t.Fatalf("login: %d %v", code, loc)
	}

	form := func(authCode string) url.Values {
		return url.Values{"grant_type": {"authorization_code"}, "code": {authCode}, "redirect_uri": {cb}, "client_id": {pubApp}, "code_verifier": {verifier}}
	}
	status, tok := c.token(form(loc.Get("code")), "", "")
	if status != 200 || tok.str("token_type") != "Bearer" {
		t.Fatalf("token: %d %v", status, tok)
	}
	claims := verifyIDToken(t, c, disc.str("jwks_uri"), tok.str("id_token"))
	if claims.str("iss") != c.url || claims.str("aud") != pubApp || claims.str("nonce") != "n-1" || claims.str("preferred_username") != "aisha" ||
		claims.str("email") != "aisha@example.org" || claims["email_verified"] != false || claims.num("exp") <= claims.num("iat") || claims.str("sub") == "aisha" {
		t.Fatalf("claims: %v", claims)
	}
	if s, info := c.getJSON(disc.str("userinfo_endpoint"), tok.str("access_token")); s != 200 || info.str("sub") != claims.str("sub") || info.str("name") != "Aisha" {
		t.Fatalf("userinfo: %d %v", s, info)
	}
	// The application's token opens nothing else, and a cloud token is not an application token.
	(&account{c: c, token: tok.str("access_token")}).want(401, "GET", "/api/v1/files", nil)
	(&account{c: c, token: tok.str("id_token")}).want(401, "GET", "/api/v1/files", nil)
	if s, _ := c.getJSON(disc.str("userinfo_endpoint"), a.token); s != 401 {
		t.Fatalf("userinfo with a cloud token: %d", s)
	}
	// Using a code twice fails and revokes what the first use produced.
	if s, r := c.token(form(loc.Get("code")), "", ""); s != 400 || r.str("error") != "invalid_grant" {
		t.Fatalf("code reuse: %d %v", s, r)
	}
	if s, _ := c.getJSON(disc.str("userinfo_endpoint"), tok.str("access_token")); s != 401 {
		t.Fatalf("token survives code reuse: %d", s)
	}

	// Single sign-on: known app, no questions.
	silent := func() string {
		t.Helper()
		_, _, loc := b.open(authzQuery(pubApp, cb))
		if loc.Get("code") == "" {
			t.Fatalf("no silent sign-in: %v", loc)
		}
		return loc.Get("code")
	}
	for name, change := range map[string]func(url.Values){
		"verifier":     func(f url.Values) { f.Set("code_verifier", strings.Repeat("x", 43)) },
		"no verifier":  func(f url.Values) { f.Del("code_verifier") },
		"redirect_uri": func(f url.Values) { f.Set("redirect_uri", cb2) },
		"client": func(f url.Values) {
			f.Set("client_id", conf.str("client_id"))
			f.Set("client_secret", conf.str("client_secret"))
		},
		"expired": func(url.Values) { c.clock.advance(authCodeTTL + time.Second) },
	} {
		f := form(silent())
		change(f)
		if s, r := c.token(f, "", ""); s != 400 || r.str("error") != "invalid_grant" {
			t.Errorf("wrong %s accepted: %d %v", name, s, r)
		}
	}

	// A second application: consent, but no password. Its secret is checked.
	q2 := authzQuery(conf.str("client_id"), cb2)
	code, page, _ = b.open(q2)
	if code != 200 || strings.Contains(page, `name="password"`) || !strings.Contains(page, `name="csrf"`) {
		t.Fatalf("consent page: %d", code)
	}
	if code, _, loc := b.submit(page, map[string]string{"csrf": "forged", "action": "allow"}); code != 401 || loc.Get("code") != "" {
		t.Fatalf("forged consent: %d %v", code, loc)
	}
	_, _, loc = b.submit(page, map[string]string{"action": "allow"})
	f := form(loc.Get("code"))
	f.Set("redirect_uri", cb2)
	f.Set("client_id", conf.str("client_id"))
	if s, r := c.token(f, "", ""); s != 401 || r.str("error") != "invalid_client" {
		t.Fatalf("missing secret: %d %v", s, r)
	}
	if s, _ := c.token(f, conf.str("client_id"), "wrong"); s != 401 {
		t.Fatalf("wrong secret: %d", s)
	}
	if s, _ := c.token(f, conf.str("client_id"), conf.str("client_secret")); s != 200 {
		t.Fatalf("right secret: %d", s)
	}

	// The desktop shell signs in with its bearer token.
	sh := authzQuery(pubApp, cb)
	sh.Set("action", "allow")
	resp, out := a.raw("POST", oidcBase+"authorize", []byte(sh.Encode()), "Content-Type", "application/x-www-form-urlencoded")
	if resp.StatusCode != 200 || !strings.Contains(string(out), "code=") {
		t.Fatalf("shell: %d %s", resp.StatusCode, out)
	}

	// Revoking access and changing the password both end it.
	if l := a.want(200, "GET", "/api/v1/oidc/grants", nil).list("grants"); len(l) != 2 {
		t.Fatalf("grants: %v", l)
	}
	s, tok := c.token(form(silent()), "", "")
	if s != 200 {
		t.Fatal(s)
	}
	a.want(200, "DELETE", "/api/v1/oidc/grants/"+pubApp, nil)
	if s, _ := c.getJSON(disc.str("userinfo_endpoint"), tok.str("access_token")); s != 401 {
		t.Fatalf("revoked app still reads: %d", s)
	}
	a.want(200, "POST", "/api/v1/auth/password", m{"password": testPassword, "new_password": "Changed12345!"})
	if _, page, _ := b.open(q2); !strings.Contains(page, `name="password"`) {
		t.Fatal("the sign-on session survives a password change")
	}
}

// verifyIDToken checks the signature the way a relying party does, from the published key only.
func verifyIDToken(t *testing.T, c *cloud, jwks, token string) result {
	t.Helper()
	_, set := c.getJSON(jwks, "")
	k := set.list("keys")[0]
	n, _ := base64.RawURLEncoding.DecodeString(k.str("n"))
	e, _ := base64.RawURLEncoding.DecodeString(k.str("e"))
	pub := &rsa.PublicKey{N: new(big.Int).SetBytes(n), E: int(new(big.Int).SetBytes(e).Int64())}
	p := strings.Split(token, ".")
	if len(p) != 3 {
		t.Fatalf("id_token: %q", token)
	}
	sig, _ := base64.RawURLEncoding.DecodeString(p[2])
	sum := sha256.Sum256([]byte(p[0] + "." + p[1]))
	if err := rsa.VerifyPKCS1v15(pub, crypto.SHA256, sum[:], sig); err != nil {
		t.Fatal(err)
	}
	var head, claims result
	raw, _ := base64.RawURLEncoding.DecodeString(p[0])
	_ = json.Unmarshal(raw, &head)
	if head.str("alg") != "RS256" || head.str("kid") != k.str("kid") {
		t.Fatalf("header: %v", head)
	}
	raw, _ = base64.RawURLEncoding.DecodeString(p[1])
	_ = json.Unmarshal(raw, &claims)
	return claims
}
