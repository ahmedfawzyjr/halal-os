package main

import (
	"crypto/hmac"
	"crypto/sha1"
	"encoding/base64"
	"fmt"
	"net/http"
	"os"
	"strings"
	"time"
)

const (
	callIdleTTL      = 2 * time.Hour
	maxCallMembers   = 16
	maxCallsPerUser  = 20
	maxMailbox       = 500
	maxSignalPayload = 128 << 10
	turnCredTTL      = time.Hour
)

// CallRoom relays WebRTC negotiation between invited people. Media flows directly between them
// (or through a TURN server), encrypted by DTLS-SRTP, and never touches this service.
// Rooms live in memory only: a call does not outlast the server process.
type CallRoom struct {
	ID         string
	Kind       string
	Owner      string
	Invited    map[string]bool
	Joined     map[string]bool
	mailbox    map[string][]CallSignal
	nextID     int64
	createdAt  time.Time
	lastActive time.Time
}

type CallSignal struct {
	ID      int64     `json:"id"`
	From    string    `json:"from"`
	Type    string    `json:"type"`
	Payload string    `json:"payload,omitempty"`
	At      time.Time `json:"at"`
}

func (c *CallRoom) view() map[string]interface{} {
	return map[string]interface{}{"id": c.ID, "kind": c.Kind, "owner": c.Owner, "invited": sortedKeys(c.Invited), "joined": sortedKeys(c.Joined), "created_at": c.createdAt}
}

func (s *CloudServer) callForLocked(id, user string) (*CallRoom, error) {
	c := s.calls[id]
	if c == nil || !c.Invited[user] || s.nowFunc().Sub(c.lastActive) > callIdleTTL {
		return nil, fail(http.StatusNotFound, "Call not found")
	}
	return c, nil
}

// ephemeral runs fn under the write lock and wakes long polls without touching the disk.
func (s *CloudServer) ephemeral(fn func() error) error { return s.update(fn) }

func (c *CallRoom) post(to string, sig CallSignal) error {
	if len(c.mailbox[to]) >= maxMailbox {
		return fail(http.StatusTooManyRequests, "The recipient is not reading signals")
	}
	sig.ID = c.nextID
	c.nextID++
	c.mailbox[to] = append(c.mailbox[to], sig)
	return nil
}

// announce tells everyone in the call about a joining or leaving participant.
func (c *CallRoom) announce(from, kind string, now time.Time) {
	for m := range c.Joined {
		if m != from {
			_ = c.post(m, CallSignal{From: from, Type: kind, At: now})
		}
	}
}

func (s *CloudServer) callCreate(w http.ResponseWriter, r *http.Request, user string) error {
	var req struct {
		Kind         string   `json:"kind"`
		Participants []string `json:"participants"`
		ChatID       string   `json:"chat_id"`
	}
	if err := decodeBody(r, &req); err != nil {
		return err
	}
	if req.Kind != "voice" && req.Kind != "video" && req.Kind != "screen" {
		return fail(http.StatusBadRequest, "kind must be voice, video or screen")
	}
	id, err := randomID("r-")
	if err != nil {
		return err
	}
	now := s.nowFunc().UTC()
	c := &CallRoom{ID: id, Kind: req.Kind, Owner: user, Invited: map[string]bool{user: true}, Joined: map[string]bool{user: true},
		mailbox: map[string][]CallSignal{}, nextID: 1, createdAt: now, lastActive: now}
	var v map[string]interface{}
	if err := s.ephemeral(func() error {
		mine := 0
		for _, o := range s.calls {
			if o.Owner == user {
				mine++
			}
		}
		if mine >= maxCallsPerUser {
			return fail(http.StatusTooManyRequests, "End an earlier call first")
		}
		if req.ChatID != "" {
			chat, err := s.chatForLocked(req.ChatID, user)
			if err != nil {
				return err
			}
			for m := range chat.Members {
				c.Invited[m] = true
			}
		}
		for _, p := range req.Participants {
			if err := s.contactAllowedLocked(user, p, messagesRule); err != nil {
				return err
			}
			c.Invited[p] = true
		}
		if len(c.Invited) < 2 || len(c.Invited) > maxCallMembers {
			return fail(http.StatusBadRequest, "A call needs 2 to %d participants", maxCallMembers)
		}
		s.calls[id] = c
		v = c.view()
		return nil
	}); err != nil {
		return err
	}
	return s.reply(w, http.StatusCreated, "Call started", v)
}

// callList shows calls the user takes part in or is being invited to. With ?wait=S it waits for one.
func (s *CloudServer) callList(w http.ResponseWriter, r *http.Request, user string) error {
	out := []map[string]interface{}{}
	if err := s.poll(r, func() bool {
		out = out[:0]
		for _, id := range sortedKeys(s.calls) {
			if c, err := s.callForLocked(id, user); err == nil {
				out = append(out, c.view())
			}
		}
		return len(out) > 0
	}); err != nil {
		return err
	}
	return s.reply(w, http.StatusOK, "Calls", map[string]interface{}{"calls": out})
}

func (s *CloudServer) callJoin(w http.ResponseWriter, r *http.Request, user string) error {
	var v map[string]interface{}
	if err := s.ephemeral(func() error {
		c, err := s.callForLocked(r.PathValue("id"), user)
		if err != nil {
			return err
		}
		c.lastActive = s.nowFunc().UTC()
		if !c.Joined[user] {
			c.announce(user, "join", c.lastActive)
			c.Joined[user] = true
		}
		v = c.view()
		return nil
	}); err != nil {
		return err
	}
	return s.reply(w, http.StatusOK, "Joined", v)
}

// callLeave leaves or declines. The call ends when its owner leaves or nobody else can take part.
func (s *CloudServer) callLeave(w http.ResponseWriter, r *http.Request, user string) error {
	if err := s.ephemeral(func() error {
		c, err := s.callForLocked(r.PathValue("id"), user)
		if err != nil {
			return err
		}
		s.leaveCallLocked(c, user)
		return nil
	}); err != nil {
		return err
	}
	return s.reply(w, http.StatusOK, "Left the call", nil)
}

func (s *CloudServer) leaveCallLocked(c *CallRoom, user string) {
	c.announce(user, "leave", s.nowFunc().UTC())
	delete(c.Joined, user)
	delete(c.Invited, user)
	delete(c.mailbox, user)
	if c.Owner == user || len(c.Invited) < 2 {
		delete(s.calls, c.ID)
	}
}

func (s *CloudServer) callSignal(w http.ResponseWriter, r *http.Request, user string) error {
	var req struct {
		To      string `json:"to"`
		Type    string `json:"type"`
		Payload string `json:"payload"`
	}
	if err := decodeBody(r, &req); err != nil {
		return err
	}
	if req.Type != "offer" && req.Type != "answer" && req.Type != "ice" {
		return fail(http.StatusBadRequest, "type must be offer, answer or ice")
	}
	if req.Payload == "" || len(req.Payload) > maxSignalPayload {
		return fail(http.StatusBadRequest, "payload is required and limited to %d bytes", maxSignalPayload)
	}
	if err := s.ephemeral(func() error {
		c, err := s.callForLocked(r.PathValue("id"), user)
		if err != nil {
			return err
		}
		if !c.Joined[user] {
			return fail(http.StatusForbidden, "Join the call first")
		}
		if !c.Joined[req.To] || req.To == user {
			return fail(http.StatusNotFound, "That participant is not in the call")
		}
		c.lastActive = s.nowFunc().UTC()
		return c.post(req.To, CallSignal{From: user, Type: req.Type, Payload: req.Payload, At: c.lastActive})
	}); err != nil {
		return err
	}
	return s.reply(w, http.StatusAccepted, "Signal queued", nil)
}

// callSignals reads the caller's own mailbox. Signals up to ?after=N are acknowledged and dropped,
// so a lost response loses nothing.
func (s *CloudServer) callSignals(w http.ResponseWriter, r *http.Request, user string) error {
	after, err := queryInt(r, "after")
	if err != nil {
		return err
	}
	s.mu.Lock()
	c, err := s.callForLocked(r.PathValue("id"), user)
	if err == nil {
		kept := []CallSignal{}
		for _, m := range c.mailbox[user] {
			if m.ID > after {
				kept = append(kept, m)
			}
		}
		c.mailbox[user], c.lastActive = kept, s.nowFunc().UTC()
	}
	s.mu.Unlock()
	if err != nil {
		return err
	}
	out := []CallSignal{}
	var callErr error
	if err := s.poll(r, func() bool {
		c, err := s.callForLocked(r.PathValue("id"), user)
		if callErr = err; err != nil {
			return true
		}
		out = append(out[:0], c.mailbox[user]...)
		return len(out) > 0
	}); err != nil {
		return err
	}
	if callErr != nil {
		return callErr
	}
	return s.reply(w, http.StatusOK, "Signals", map[string]interface{}{"signals": out})
}

func (s *CloudServer) purgeCallsLocked(now time.Time) {
	for id, c := range s.calls {
		if now.Sub(c.lastActive) > callIdleTTL {
			delete(s.calls, id)
		}
	}
}

// iceServers lists the STUN and TURN servers the operator configured. TURN logins are short-lived and
// derived from a secret shared with the TURN server (coturn's use-auth-secret).
func (s *CloudServer) iceServers(w http.ResponseWriter, r *http.Request, user string) error {
	list := []map[string]interface{}{}
	if u := splitList(os.Getenv("HALAL_STUN_URLS")); len(u) > 0 {
		list = append(list, map[string]interface{}{"urls": u})
	}
	if u, secret := splitList(os.Getenv("HALAL_TURN_URLS")), os.Getenv("HALAL_TURN_SECRET"); len(u) > 0 && secret != "" {
		s.mu.RLock()
		name := fmt.Sprintf("%d:%s", s.nowFunc().Add(turnCredTTL).Unix(), s.users[user].Subject)
		s.mu.RUnlock()
		mac := hmac.New(sha1.New, []byte(secret))
		mac.Write([]byte(name))
		list = append(list, map[string]interface{}{"urls": u, "username": name, "credential": base64.StdEncoding.EncodeToString(mac.Sum(nil))})
	}
	return s.reply(w, http.StatusOK, "ICE servers", map[string]interface{}{"ice_servers": list})
}

func splitList(v string) []string {
	out := []string{}
	for _, p := range strings.Split(v, ",") {
		if p = strings.TrimSpace(p); p != "" {
			out = append(out, p)
		}
	}
	return out
}
