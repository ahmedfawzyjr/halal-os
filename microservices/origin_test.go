package main

import (
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"
)

func TestListenAddrDefaultsToLoopback(t *testing.T) {
	t.Setenv("HALAL_BIND_ADDR", "")
	if got := listenAddr("9000"); got != "127.0.0.1:9000" {
		t.Errorf("default bind: got %s", got)
	}
	if got := listenAddr(":9000"); got != "127.0.0.1:9000" {
		t.Errorf("legacy ':port' form: got %s", got)
	}
	t.Setenv("HALAL_BIND_ADDR", "0.0.0.0")
	if got := listenAddr("9000"); got != "0.0.0.0:9000" {
		t.Errorf("explicit bind: got %s", got)
	}
}

func TestOnlyTrustedBrowserOriginsAreServed(t *testing.T) {
	t.Setenv("HALAL_ALLOWED_ORIGINS", "https://shell.example.org")
	hub, err := NewServicesHub(t.TempDir(), "all")
	if err != nil {
		t.Fatal(err)
	}
	h := hub.Handler()

	for origin, trusted := range map[string]bool{
		"":                                  true, // curl, systemd, probes
		"http://127.0.0.1:3000":             true,
		"http://localhost:3000":             true,
		"tauri://localhost":                 true,
		"https://tauri.localhost":           true,
		"https://shell.example.org":         true,
		"https://evil.example":              false,
		"http://localhost.evil.example":     false,
		"http://127.0.0.1.evil.example":     false,
		"https://shell.example.org.evil.io": false,
		"null":                              false,
	} {
		// text/plain needs no CORS preflight, so the server itself must refuse it.
		req := httptest.NewRequest(http.MethodGet, "/health", strings.NewReader(""))
		req.Header.Set("Content-Type", "text/plain")
		if origin != "" {
			req.Header.Set("Origin", origin)
		}
		rec := httptest.NewRecorder()
		h.ServeHTTP(rec, req)
		acao := rec.Header().Get("Access-Control-Allow-Origin")
		if trusted && (rec.Code != http.StatusOK || acao != origin) {
			t.Errorf("%q: expected 200 and an echoed origin, got %d %q", origin, rec.Code, acao)
		}
		if !trusted && (rec.Code != http.StatusForbidden || acao != "") {
			t.Errorf("%q: expected 403 without CORS, got %d %q", origin, rec.Code, acao)
		}
	}
}
