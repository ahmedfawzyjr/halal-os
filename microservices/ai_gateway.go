package main

import (
	"bytes"
	"encoding/json"
	"io"
	"net"
	"net/http"
	"os"
	"sync"
	"time"
)

type rateBucket struct {
	tokens float64
	last   time.Time
}

type AIGatewayService struct {
	mu         sync.Mutex
	aminaURL   string
	ollamaURL  string
	buckets    map[string]*rateBucket
	maxTokens  float64
	refillRate float64
	client     *http.Client
}

func NewAIGatewayService() *AIGatewayService {
	amina := os.Getenv("HALAL_AMINA_URL")
	if amina == "" {
		amina = "http://127.0.0.1:8088"
	}
	ollama := os.Getenv("HALAL_OLLAMA_URL")
	if ollama == "" {
		ollama = "http://127.0.0.1:11434"
	}
	return &AIGatewayService{
		aminaURL:   amina,
		ollamaURL:  ollama,
		buckets:    make(map[string]*rateBucket),
		maxTokens:  20,
		refillRate: 5, // 5 req/s
		client:     &http.Client{Timeout: 8 * time.Second},
	}
}

func (g *AIGatewayService) allow(ip string) bool {
	g.mu.Lock()
	defer g.mu.Unlock()
	now := time.Now()
	b, ok := g.buckets[ip]
	if !ok {
		g.buckets[ip] = &rateBucket{tokens: g.maxTokens - 1, last: now}
		return true
	}
	elapsed := now.Sub(b.last).Seconds()
	b.last = now
	b.tokens += elapsed * g.refillRate
	if b.tokens > g.maxTokens {
		b.tokens = g.maxTokens
	}
	if b.tokens < 1 {
		return false
	}
	b.tokens--
	return true
}

func (g *AIGatewayService) modelsHandler(w http.ResponseWriter, _ *http.Request) {
	writeJSON(w, http.StatusOK, map[string]interface{}{
		"status": "success",
		"routes": []map[string]string{
			{"id": "amina-local", "engine": "Amina Sovereign NLU + FTS5 RAG", "upstream": g.aminaURL, "privacy": "LOCAL_ONLY"},
			{"id": "ollama-local", "engine": "Ollama Local LLM Bridge (Qwen/Gemma/Llama/Mistral)", "upstream": g.ollamaURL, "privacy": "LOCAL_ONLY"},
		},
	})
}

func (g *AIGatewayService) routeHandler(w http.ResponseWriter, r *http.Request) {
	if r.Method != http.MethodPost {
		writeJSON(w, http.StatusMethodNotAllowed, map[string]interface{}{"status": "error", "message": "POST required"})
		return
	}
	ip, _, err := net.SplitHostPort(r.RemoteAddr)
	if err != nil {
		ip = r.RemoteAddr
	}
	if !g.allow(ip) {
		writeJSON(w, http.StatusTooManyRequests, map[string]interface{}{"status": "error", "message": "Rate limit exceeded"})
		return
	}
	var req struct {
		Target string `json:"target"` // amina-local | ollama-local
		Prompt string `json:"prompt"`
		Model  string `json:"model"`
	}
	if err := json.NewDecoder(r.Body).Decode(&req); err != nil || req.Prompt == "" {
		writeJSON(w, http.StatusBadRequest, map[string]interface{}{"status": "error", "message": "prompt required"})
		return
	}
	if req.Target == "" {
		req.Target = "amina-local"
	}
	var upstreamURL string
	var payload []byte
	if req.Target == "ollama-local" {
		upstreamURL = g.ollamaURL + "/api/generate"
		model := req.Model
		if model == "" {
			model = "qwen2.5:7b"
		}
		payload, _ = json.Marshal(map[string]interface{}{"model": model, "prompt": req.Prompt, "stream": false})
	} else {
		upstreamURL = g.aminaURL + "/api/v1/chat"
		payload, _ = json.Marshal(map[string]interface{}{"prompt": req.Prompt})
	}
	resp, err := g.client.Post(upstreamURL, "application/json", bytes.NewReader(payload))
	if err != nil {
		writeJSON(w, http.StatusServiceUnavailable, map[string]interface{}{
			"status": "offline", "target": req.Target, "upstream": upstreamURL, "message": "Local AI backend unreachable",
		})
		return
	}
	defer resp.Body.Close()
	body, _ := io.ReadAll(resp.Body)
	w.Header().Set("Content-Type", "application/json")
	w.WriteHeader(resp.StatusCode)
	_, _ = w.Write(body)
}
