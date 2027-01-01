package main

import (
	"net"
	"net/http"
	"net/url"
	"os"
	"strings"
)

// listenAddr binds to loopback unless HALAL_BIND_ADDR says otherwise (containers set 0.0.0.0).
func listenAddr(port string) string {
	host := os.Getenv("HALAL_BIND_ADDR")
	if host == "" {
		host = "127.0.0.1"
	}
	return net.JoinHostPort(host, strings.TrimPrefix(port, ":"))
}

// originAllowed trusts pages served from this machine, the Tauri shell, and the
// comma-separated origins in HALAL_ALLOWED_ORIGINS.
func originAllowed(origin string) bool {
	for _, extra := range strings.Split(os.Getenv("HALAL_ALLOWED_ORIGINS"), ",") {
		if extra = strings.TrimSpace(extra); extra != "" && extra == origin {
			return true
		}
	}
	if iss, err := url.Parse(issuerFromEnv()); err == nil && iss.Scheme+"://"+iss.Host == origin {
		return true // the sign-in page served by this server posts back to itself
	}
	u, err := url.Parse(origin)
	if err != nil {
		return false
	}
	switch u.Scheme {
	case "http", "https", "tauri":
	default:
		return false
	}
	host := u.Hostname()
	return host == "localhost" || host == "127.0.0.1" || host == "::1" || host == "tauri.localhost"
}

// guardOrigin refuses requests that a browser sends on behalf of an untrusted site.
// CORS headers alone are not enough: a "simple" cross-site POST runs without a preflight.
func guardOrigin(next http.Handler) http.Handler {
	return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		w.Header().Set("Vary", "Origin")
		if origin := r.Header.Get("Origin"); origin != "" {
			if !originAllowed(origin) {
				http.Error(w, `{"status":"error","message":"origin not allowed"}`, http.StatusForbidden)
				return
			}
			w.Header().Set("Access-Control-Allow-Origin", origin)
			w.Header().Set("Access-Control-Expose-Headers", "ETag, Content-Range, Accept-Ranges, Content-Disposition, Retry-After")
		}
		next.ServeHTTP(w, r)
	})
}
