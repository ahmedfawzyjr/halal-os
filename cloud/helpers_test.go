package main

import (
	"bytes"
	"encoding/json"
	"fmt"
	"io"
	"math/rand"
	"net/http"
	"net/http/httptest"
	"strings"
	"sync/atomic"
	"testing"
	"time"
)

const testPassword = "Password12345!"

// testClock is a clock the test can move while the server is running.
type testClock struct{ offset atomic.Int64 }

func (c *testClock) now() time.Time          { return time.Now().Add(time.Duration(c.offset.Load())) }
func (c *testClock) advance(d time.Duration) { c.offset.Add(int64(d)) }

type cloud struct {
	t     *testing.T
	srv   *CloudServer
	url   string
	dir   string
	clock *testClock
}

var testSecret = []byte("test-secret-key-at-least-32-bytes-long!")

func startCloud(t *testing.T) *cloud { return openCloud(t, t.TempDir()) }

func openCloud(t *testing.T, dir string) *cloud {
	t.Helper()
	srv, err := NewCloudServer(dir, testSecret)
	if err != nil {
		t.Fatal(err)
	}
	c := &cloud{t: t, srv: srv, dir: dir, clock: &testClock{}}
	srv.nowFunc = c.clock.now
	ts := httptest.NewServer(srv.Handler())
	c.url, srv.issuer = ts.URL, ts.URL
	t.Cleanup(func() { srv.Close(); ts.Close() })
	return c
}

type account struct {
	c     *cloud
	name  string
	token string
}

func (c *cloud) user(name string) *account {
	c.t.Helper()
	a := &account{c: c, name: name}
	a.token = a.want(201, "POST", "/api/v1/auth/register", map[string]string{"username": name, "password": testPassword}).str("token")
	return a
}

func (c *cloud) anon() *account { return &account{c: c} }

type result map[string]interface{}

func (r result) str(k string) string { s, _ := r[k].(string); return s }
func (r result) num(k string) int    { f, _ := r[k].(float64); return int(f) }
func (r result) obj(k string) result { m, _ := r[k].(map[string]interface{}); return m }
func (r result) list(k string) []result {
	out := []result{}
	l, _ := r[k].([]interface{})
	for _, v := range l {
		out = append(out, v.(map[string]interface{}))
	}
	return out
}

func (a *account) raw(method, path string, body []byte, headers ...string) (*http.Response, []byte) {
	a.c.t.Helper()
	req, err := http.NewRequest(method, a.c.url+path, bytes.NewReader(body))
	if err != nil {
		a.c.t.Fatal(err)
	}
	if a.token != "" {
		req.Header.Set("Authorization", "Bearer "+a.token)
	}
	for i := 0; i+1 < len(headers); i += 2 {
		req.Header.Set(headers[i], headers[i+1])
	}
	resp, err := http.DefaultTransport.RoundTrip(req)
	if err != nil {
		a.c.t.Fatal(err)
	}
	defer resp.Body.Close()
	out, err := io.ReadAll(resp.Body)
	if err != nil {
		a.c.t.Fatal(err)
	}
	return resp, out
}

func (a *account) call(method, path string, body interface{}) (int, string, result) {
	a.c.t.Helper()
	var raw []byte
	if body != nil {
		raw, _ = json.Marshal(body)
	}
	resp, out := a.raw(method, path, raw, "Content-Type", "application/json")
	var env struct {
		Message string `json:"message"`
		Data    result `json:"data"`
	}
	_ = json.Unmarshal(out, &env)
	return resp.StatusCode, env.Message, env.Data
}

func (a *account) want(code int, method, path string, body interface{}) result {
	a.c.t.Helper()
	got, msg, data := a.call(method, path, body)
	if got != code {
		a.c.t.Fatalf("%s: %s %s: want %d, got %d (%s)", a.name, method, path, code, got, msg)
	}
	return data
}

func (a *account) upload(path string, content []byte, headers ...string) result {
	a.c.t.Helper()
	resp, out := a.raw("PUT", "/api/v1/files?path="+path, content, append([]string{"Content-Type", "application/octet-stream"}, headers...)...)
	if resp.StatusCode/100 != 2 {
		a.c.t.Fatalf("upload %s: %d %s", path, resp.StatusCode, out)
	}
	var env struct{ Data result }
	_ = json.Unmarshal(out, &env)
	return env.Data
}

func (a *account) download(id string) []byte {
	a.c.t.Helper()
	resp, out := a.raw("GET", "/api/v1/files/"+id+"/content", nil)
	if resp.StatusCode != 200 {
		a.c.t.Fatalf("download: %d %s", resp.StatusCode, out)
	}
	return out
}

func noise(seed int64, n int) []byte {
	b := make([]byte, n)
	rand.New(rand.NewSource(seed)).Read(b)
	return b
}

type m = map[string]interface{}

// TestEveryUserEndpointNeedsAToken walks the whole route table without credentials.
func TestEveryUserEndpointNeedsAToken(t *testing.T) {
	c := startCloud(t)
	stale := c.user("gone")
	stale.want(200, "POST", "/api/v1/auth/logout", nil)
	n := 0
	for _, pattern := range sortedKeys(c.srv.userRoutes()) {
		method, path, _ := strings.Cut(pattern, " ")
		path = strings.NewReplacer("{id}", "x", "{link}", "x", "{name}", "gone", "{invite}", "x", "{file}", "x", "{rev}", "1", "{version}", "1").Replace(path)
		for who, a := range map[string]*account{"anonymous": c.anon(), "logged out": stale} {
			if code, _, _ := a.call(method, path, m{}); code != 401 {
				t.Errorf("%s %s %s: want 401, got %d", who, method, path, code)
			}
		}
		n++
	}
	for _, path := range []string{"/api/v1/p2p/signal?peer_id=x", "/api/v1/p2p/peers", "/api/v1/sync/pull", "/api/v1/messages/inbox"} {
		c.anon().want(401, "GET", path, nil)
	}
	if n < 70 {
		t.Fatalf("only %d routes checked", n)
	}
}

func TestErrorsDoNotLeakInternals(t *testing.T) {
	c := startCloud(t)
	rec := httptest.NewRecorder()
	c.srv.writeError(rec, httptest.NewRequest("GET", sharePrefix+"secret-token", nil), fmt.Errorf("open /var/lib/secret: denied"))
	if rec.Code != 500 || strings.Contains(rec.Body.String(), "/var/lib") {
		t.Fatalf("internal error leaked: %d %s", rec.Code, rec.Body)
	}
	if p := redactedPath(sharePrefix + "secret-token"); strings.Contains(p, "secret-token") {
		t.Fatalf("share token would be logged: %s", p)
	}
}

func TestBodyLimit(t *testing.T) {
	c := startCloud(t)
	a := c.user("aisha")
	big := append([]byte(`{"title":"`), bytes.Repeat([]byte("x"), maxJSONBody+10)...)
	resp, _ := a.raw("POST", "/api/v1/documents", big)
	if resp.StatusCode != http.StatusRequestEntityTooLarge {
		t.Fatalf("want 413, got %d", resp.StatusCode)
	}
}

func TestCorruptStateStopsTheServer(t *testing.T) {
	dir := t.TempDir()
	c := openCloud(t, dir)
	c.user("aisha")
	if err := writeFileUnique(c.srv.usersPath(), []byte("{broken")); err != nil {
		t.Fatal(err)
	}
	if _, err := NewCloudServer(dir, testSecret); err == nil {
		t.Fatal("a corrupt users.json must not be replaced by an empty one")
	}
}

func itoa(n int) string { return fmt.Sprint(n) }
