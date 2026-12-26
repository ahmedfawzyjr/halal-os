package main

import (
	"encoding/json"
	"fmt"
	"net/http"
	"os"
	"path/filepath"
	"sync"
	"time"
)

type Notification struct {
	ID        int       `json:"id"`
	Recipient string    `json:"recipient"`
	Category  string    `json:"category"` // adhan | security | system | community
	Title     string    `json:"title"`
	Body      string    `json:"body"`
	Priority  string    `json:"priority"` // low | normal | high | critical
	Read      bool      `json:"read"`
	CreatedAt time.Time `json:"created_at"`
}

type NotifierService struct {
	mu      sync.RWMutex
	dataDir string
	items   []Notification
	subs    map[chan Notification]string
}

func NewNotifierService(dataDir string) (*NotifierService, error) {
	if err := os.MkdirAll(dataDir, 0700); err != nil {
		return nil, err
	}
	n := &NotifierService{
		dataDir: dataDir,
		items:   make([]Notification, 0),
		subs:    make(map[chan Notification]string),
	}
	n.load()
	return n, nil
}

func (n *NotifierService) filePath() string { return filepath.Join(n.dataDir, "notifications.json") }

func (n *NotifierService) load() {
	if raw, err := os.ReadFile(n.filePath()); err == nil {
		_ = json.Unmarshal(raw, &n.items)
	}
}

func (n *NotifierService) save() {
	data, _ := json.MarshalIndent(n.items, "", "  ")
	_ = os.WriteFile(n.filePath(), data, 0600)
}

func (n *NotifierService) sendHandler(w http.ResponseWriter, r *http.Request) {
	if r.Method != http.MethodPost {
		writeJSON(w, http.StatusMethodNotAllowed, map[string]interface{}{"status": "error", "message": "POST required"})
		return
	}
	var req struct {
		Recipient string `json:"recipient"`
		Category  string `json:"category"`
		Title     string `json:"title"`
		Body      string `json:"body"`
		Priority  string `json:"priority"`
	}
	if err := json.NewDecoder(r.Body).Decode(&req); err != nil || req.Title == "" {
		writeJSON(w, http.StatusBadRequest, map[string]interface{}{"status": "error", "message": "title required"})
		return
	}
	if req.Recipient == "" {
		req.Recipient = "broadcast"
	}
	if req.Category == "" {
		req.Category = "system"
	}
	if req.Priority == "" {
		req.Priority = "normal"
	}
	n.mu.Lock()
	item := Notification{
		ID: len(n.items) + 1, Recipient: req.Recipient, Category: req.Category,
		Title: req.Title, Body: req.Body, Priority: req.Priority, CreatedAt: time.Now().UTC(),
	}
	n.items = append(n.items, item)
	n.save()
	for ch, user := range n.subs {
		if user == "" || user == req.Recipient || req.Recipient == "broadcast" {
			select {
			case ch <- item:
			default:
			}
		}
	}
	n.mu.Unlock()
	writeJSON(w, http.StatusCreated, map[string]interface{}{"status": "success", "notification": item})
}

func (n *NotifierService) listHandler(w http.ResponseWriter, r *http.Request) {
	user := r.URL.Query().Get("user")
	cat := r.URL.Query().Get("category")
	n.mu.RLock()
	out := make([]Notification, 0)
	for _, it := range n.items {
		if user != "" && it.Recipient != user && it.Recipient != "broadcast" {
			continue
		}
		if cat != "" && it.Category != cat {
			continue
		}
		out = append(out, it)
	}
	n.mu.RUnlock()
	writeJSON(w, http.StatusOK, map[string]interface{}{"status": "success", "count": len(out), "notifications": out})
}

func (n *NotifierService) ackHandler(w http.ResponseWriter, r *http.Request) {
	if r.Method != http.MethodPost {
		writeJSON(w, http.StatusMethodNotAllowed, map[string]interface{}{"status": "error", "message": "POST required"})
		return
	}
	var req struct {
		ID int `json:"id"`
	}
	if err := json.NewDecoder(r.Body).Decode(&req); err != nil || req.ID <= 0 {
		writeJSON(w, http.StatusBadRequest, map[string]interface{}{"status": "error", "message": "valid id required"})
		return
	}
	n.mu.Lock()
	defer n.mu.Unlock()
	for i := range n.items {
		if n.items[i].ID == req.ID {
			n.items[i].Read = true
			n.save()
			writeJSON(w, http.StatusOK, map[string]interface{}{"status": "success", "notification": n.items[i]})
			return
		}
	}
	writeJSON(w, http.StatusNotFound, map[string]interface{}{"status": "error", "message": "Notification not found"})
}

func (n *NotifierService) streamHandler(w http.ResponseWriter, r *http.Request) {
	user := r.URL.Query().Get("user")
	once := r.URL.Query().Get("once") == "1"
	w.Header().Set("Content-Type", "text/event-stream")
	w.Header().Set("Cache-Control", "no-cache")
	w.Header().Set("Connection", "keep-alive")
	flusher, ok := w.(http.Flusher)
	if !ok {
		writeJSON(w, http.StatusInternalServerError, map[string]interface{}{"status": "error", "message": "SSE unsupported"})
		return
	}
	if once {
		n.mu.RLock()
		count := 0
		for _, it := range n.items {
			if user == "" || it.Recipient == user || it.Recipient == "broadcast" {
				b, _ := json.Marshal(it)
				fmt.Fprintf(w, "data: %s\n\n", b)
				count++
			}
		}
		n.mu.RUnlock()
		if count == 0 {
			fmt.Fprintf(w, "event: heartbeat\ndata: {\"pending\":0}\n\n")
		}
		flusher.Flush()
		return
	}
	ch := make(chan Notification, 16)
	n.mu.Lock()
	n.subs[ch] = user
	n.mu.Unlock()
	defer func() {
		n.mu.Lock()
		delete(n.subs, ch)
		n.mu.Unlock()
		close(ch)
	}()
	fmt.Fprintf(w, "event: connected\ndata: {\"user\":\"%s\"}\n\n", user)
	flusher.Flush()
	ctx := r.Context()
	for {
		select {
		case <-ctx.Done():
			return
		case msg := <-ch:
			b, _ := json.Marshal(msg)
			fmt.Fprintf(w, "data: %s\n\n", b)
			flusher.Flush()
		}
	}
}
