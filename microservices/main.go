package main

import (
	"encoding/json"
	"flag"
	"fmt"
	"log"
	"net/http"
	"os"
	"path/filepath"
	"sync/atomic"
)

type ServicesHub struct {
	updater   *UpdaterService
	notifier  *NotifierService
	telemetry *TelemetryService
	aiGateway *AIGatewayService
	mode      string
	reqTotal  atomic.Int64
}

func writeJSON(w http.ResponseWriter, code int, payload interface{}) {
	w.Header().Set("Content-Type", "application/json")
	w.Header().Set("Access-Control-Allow-Methods", "GET, POST, OPTIONS")
	w.Header().Set("Access-Control-Allow-Headers", "Content-Type, Authorization")
	w.WriteHeader(code)
	_ = json.NewEncoder(w).Encode(payload)
}

func withCORS(next http.HandlerFunc) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		w.Header().Set("Access-Control-Allow-Methods", "GET, POST, OPTIONS")
		w.Header().Set("Access-Control-Allow-Headers", "Content-Type, Authorization")
		if r.Method == http.MethodOptions {
			w.WriteHeader(http.StatusNoContent)
			return
		}
		next(w, r)
	}
}

func NewServicesHub(dataDir, mode string) (*ServicesHub, error) {
	if dataDir == "" {
		dataDir = filepath.Join(".", "data")
	}
	if mode == "" {
		mode = "all"
	}
	upd, err := NewUpdaterService(filepath.Join(dataDir, "updater"))
	if err != nil {
		return nil, err
	}
	not, err := NewNotifierService(filepath.Join(dataDir, "notifier"))
	if err != nil {
		return nil, err
	}
	tel, err := NewTelemetryService(filepath.Join(dataDir, "telemetry"))
	if err != nil {
		return nil, err
	}
	return &ServicesHub{
		updater:   upd,
		notifier:  not,
		telemetry: tel,
		aiGateway: NewAIGatewayService(),
		mode:      mode,
	}, nil
}

func (h *ServicesHub) Handler() http.Handler {
	mux := http.NewServeMux()
	mux.HandleFunc("/health", withCORS(func(w http.ResponseWriter, _ *http.Request) {
		writeJSON(w, http.StatusOK, map[string]interface{}{
			"status":   "healthy",
			"service":  "halal-microservices-hub",
			"version":  "2.0.0",
			"mode":     h.mode,
			"services": []string{"halal-update", "halal-notification", "halal-telemetry", "halal-ai-gateway"},
		})
	}))
	mux.HandleFunc("/metrics", func(w http.ResponseWriter, _ *http.Request) {
		h.notifier.mu.RLock()
		notCount := len(h.notifier.items)
		h.notifier.mu.RUnlock()
		h.telemetry.mu.RLock()
		optInCount := 0
		for _, ok := range h.telemetry.consent {
			if ok {
				optInCount++
			}
		}
		h.telemetry.mu.RUnlock()
		w.Header().Set("Content-Type", "text/plain; version=0.0.4")
		fmt.Fprintf(w, "# HELP halal_microservices_requests_total Total HTTP requests\n# TYPE halal_microservices_requests_total counter\nhalal_microservices_requests_total %d\n", h.reqTotal.Load())
		fmt.Fprintf(w, "# HELP halal_os_version_info Running Halal OS version\n# TYPE halal_os_version_info gauge\nhalal_os_version_info{version=%q} 1\n", h.updater.layout.currentVersion())
		fmt.Fprintf(w, "# HELP halal_notifications_total Queued notifications\n# TYPE halal_notifications_total gauge\nhalal_notifications_total %d\n", notCount)
		fmt.Fprintf(w, "# HELP halal_telemetry_opt_in_clients Opt-in telemetry clients\n# TYPE halal_telemetry_opt_in_clients gauge\nhalal_telemetry_opt_in_clients %d\n", optInCount)
	})

	if h.mode == "all" || h.mode == "update" {
		mux.HandleFunc("/api/v1/updates/check", withCORS(h.updater.checkHandler))
		mux.HandleFunc("/api/v1/updates/apply", withCORS(h.updater.requireAdmin(h.updater.applyHandler)))
		mux.HandleFunc("/api/v1/updates/rollback", withCORS(h.updater.requireAdmin(h.updater.rollbackHandler)))
		mux.HandleFunc("/api/v1/updates/status", withCORS(h.updater.statusHandler))
	}
	if h.mode == "all" || h.mode == "notify" {
		mux.HandleFunc("/api/v1/notifications/send", withCORS(h.notifier.sendHandler))
		mux.HandleFunc("/api/v1/notifications/list", withCORS(h.notifier.listHandler))
		mux.HandleFunc("/api/v1/notifications/ack", withCORS(h.notifier.ackHandler))
		mux.HandleFunc("/api/v1/notifications/stream", withCORS(h.notifier.streamHandler))
	}
	if h.mode == "all" || h.mode == "telemetry" {
		mux.HandleFunc("/api/v1/telemetry/consent", withCORS(h.telemetry.consentHandler))
		mux.HandleFunc("/api/v1/telemetry/event", withCORS(h.telemetry.eventHandler))
		mux.HandleFunc("/api/v1/telemetry/aggregate", withCORS(h.telemetry.aggregateHandler))
	}
	if h.mode == "all" || h.mode == "ai-gateway" {
		mux.HandleFunc("/api/v1/ai/models", withCORS(h.aiGateway.modelsHandler))
		mux.HandleFunc("/api/v1/ai/route", withCORS(h.aiGateway.routeHandler))
	}
	return guardOrigin(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		h.reqTotal.Add(1)
		mux.ServeHTTP(w, r)
	}))
}

func main() {
	defaultPort := os.Getenv("PORT")
	if defaultPort == "" {
		defaultPort = "8084"
	}
	port := flag.String("port", defaultPort, "HTTP listen port")
	dataDir := flag.String("data-dir", os.Getenv("HALAL_SERVICES_DATA_DIR"), "State data directory")
	mode := flag.String("service", "all", "Service mode: all|update|notify|telemetry|ai-gateway")
	apply := flag.String("apply-update", "", "root: install this staged release, then exit")
	rollback := flag.Bool("rollback-update", false, "root: return to the previous release, then exit")
	newKey := flag.String("generate-update-key", "", "maintainer: write a new release key to this file and print its public key")
	sign := flag.String("sign-release", "", "maintainer: print the signed release file for this bundle")
	key := flag.String("key", "", "release key file for -sign-release")
	version := flag.String("release-version", "", "version for -sign-release")
	channel := flag.String("channel", "stable", "channel for -sign-release")
	notes := flag.String("notes", "", "notes for -sign-release")
	flag.Parse()

	var done bool
	var cmdErr error
	switch {
	case *apply != "":
		done, cmdErr = true, systemLayout.record("update to "+*apply, systemLayout.applyStaged(*apply))
	case *rollback:
		done, cmdErr = true, systemLayout.record("rollback", systemLayout.rollback())
	case *newKey != "":
		done, cmdErr = true, generateUpdateKey(*newKey)
	case *sign != "":
		var rel OSRelease
		if rel, cmdErr = signBundle(*sign, *key, *version, *channel, *notes); cmdErr == nil {
			cmdErr = json.NewEncoder(os.Stdout).Encode(rel)
		}
		done = true
	}
	if cmdErr != nil {
		log.Fatal(cmdErr)
	}
	if done {
		return
	}

	hub, err := NewServicesHub(*dataDir, *mode)
	if err != nil {
		log.Fatalf("Failed to initialize microservices hub: %v", err)
	}
	addr := listenAddr(*port)
	fmt.Printf("☪ Halal OS Microservices Hub (update + notify + telemetry + ai-gateway) on %s\n", addr)
	log.Fatal(http.ListenAndServe(addr, hub.Handler()))
}
