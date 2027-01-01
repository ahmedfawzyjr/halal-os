package main

import (
	"net/http"
	"strings"
	"time"
)

const (
	maxChatMembers  = 256
	maxChatMessages = 20000
	maxCiphertext   = 1 << 20
	maxAttachments  = 20
)

// GroupChat is a private group. The server stores ciphertext only. KeyEpoch grows whenever the
// membership changes, and a message must name the current epoch, so nobody can go on writing
// under a key that a removed member still has.
type GroupChat struct {
	ID        string                `json:"id"`
	Name      string                `json:"name"`
	KeyEpoch  int                   `json:"key_epoch"`
	Members   map[string]ChatMember `json:"members"`
	Messages  []GroupMessage        `json:"messages"`
	NextID    int64                 `json:"next_id"`
	CreatedAt time.Time             `json:"created_at"`
}

type ChatMember struct {
	Role  string `json:"role"`
	Since int64  `json:"since"` // messages up to this id were sent before the member joined
}

type GroupMessage struct {
	ID          int64     `json:"id"`
	From        string    `json:"from"`
	KeyEpoch    int       `json:"key_epoch"`
	Ciphertext  string    `json:"ciphertext"`
	Nonce       string    `json:"nonce"`
	Attachments []string  `json:"attachments,omitempty"`
	SentAt      time.Time `json:"sent_at"`
}

func (c *GroupChat) clone() *GroupChat {
	n := *c
	n.Members = make(map[string]ChatMember, len(c.Members))
	for k, v := range c.Members {
		n.Members[k] = v
	}
	return &n
}

func (c *GroupChat) view(user string) map[string]interface{} {
	members := []map[string]string{}
	for _, m := range sortedKeys(c.Members) {
		members = append(members, map[string]string{"username": m, "role": c.Members[m].Role})
	}
	return map[string]interface{}{"id": c.ID, "name": c.Name, "key_epoch": c.KeyEpoch, "members": members, "last_message_id": c.NextID - 1, "created_at": c.CreatedAt}
}

func (s *CloudServer) chatForLocked(id, user string) (*GroupChat, error) {
	c := s.chats[id]
	if c == nil {
		return nil, fail(http.StatusNotFound, "Chat not found")
	}
	if _, ok := c.Members[user]; !ok {
		return nil, fail(http.StatusNotFound, "Chat not found")
	}
	return c, nil
}

func (s *CloudServer) changeChat(r *http.Request, user string, fn func(c *GroupChat) error) (*GroupChat, error) {
	var out *GroupChat
	err := s.update(func() error {
		c, err := s.chatForLocked(r.PathValue("id"), user)
		if err != nil {
			return err
		}
		out = c.clone()
		if err := fn(out); err != nil {
			return err
		}
		s.chats[c.ID] = out
		return nil
	}, "chats")
	return out, err
}

func messagesRule(p PrivacySettings) string { return p.AllowMessagesFrom }

func (s *CloudServer) chatCreate(w http.ResponseWriter, r *http.Request, user string) error {
	var req struct {
		Name    string   `json:"name"`
		Members []string `json:"members"`
	}
	if err := decodeBody(r, &req); err != nil {
		return err
	}
	if req.Name = strings.TrimSpace(req.Name); req.Name == "" || !plainText(req.Name, 200) || len(req.Members) >= maxChatMembers {
		return fail(http.StatusBadRequest, "A chat needs a name and fewer than %d members", maxChatMembers)
	}
	id, err := randomID("g-")
	if err != nil {
		return err
	}
	c := &GroupChat{ID: id, Name: req.Name, KeyEpoch: 1, NextID: 1, CreatedAt: s.nowFunc().UTC(), Members: map[string]ChatMember{user: {Role: roleOwner}}}
	if err := s.update(func() error {
		for _, m := range req.Members {
			if m == user {
				continue
			}
			if err := s.contactAllowedLocked(user, m, messagesRule); err != nil {
				return err
			}
			c.Members[m] = ChatMember{Role: roleMember}
		}
		s.chats[id] = c
		return nil
	}, "chats"); err != nil {
		return err
	}
	return s.reply(w, http.StatusCreated, "Chat created", c.view(user))
}

func (s *CloudServer) chatList(w http.ResponseWriter, r *http.Request, user string) error {
	out := []map[string]interface{}{}
	_ = s.view(func() error {
		for _, id := range sortedKeys(s.chats) {
			if _, ok := s.chats[id].Members[user]; ok {
				out = append(out, s.chats[id].view(user))
			}
		}
		return nil
	})
	return s.reply(w, http.StatusOK, "Chats", map[string]interface{}{"chats": out})
}

func (s *CloudServer) chatGet(w http.ResponseWriter, r *http.Request, user string) error {
	s.mu.RLock()
	c, err := s.chatForLocked(r.PathValue("id"), user)
	s.mu.RUnlock()
	if err != nil {
		return err
	}
	return s.reply(w, http.StatusOK, "Chat", c.view(user))
}

func (s *CloudServer) chatDelete(w http.ResponseWriter, r *http.Request, user string) error {
	if err := s.update(func() error {
		c, err := s.chatForLocked(r.PathValue("id"), user)
		if err != nil {
			return err
		}
		if c.Members[user].Role != roleOwner {
			return fail(http.StatusForbidden, "Only the owner can delete the chat")
		}
		delete(s.chats, c.ID)
		return nil
	}, "chats"); err != nil {
		return err
	}
	return s.reply(w, http.StatusOK, "Chat deleted", nil)
}

func (s *CloudServer) chatMemberAdd(w http.ResponseWriter, r *http.Request, user string) error {
	var req struct {
		Username string `json:"username"`
	}
	if err := decodeBody(r, &req); err != nil {
		return err
	}
	c, err := s.changeChat(r, user, func(c *GroupChat) error {
		if c.Members[user].Role != roleOwner {
			return fail(http.StatusForbidden, "Only the owner can add members")
		}
		if _, ok := c.Members[req.Username]; ok {
			return fail(http.StatusConflict, "Already a member")
		}
		if len(c.Members) >= maxChatMembers {
			return fail(http.StatusConflict, "The chat is full")
		}
		if err := s.contactAllowedLocked(user, req.Username, messagesRule); err != nil {
			return err
		}
		c.Members[req.Username] = ChatMember{Role: roleMember, Since: c.NextID - 1}
		c.KeyEpoch++
		return nil
	})
	if err != nil {
		return err
	}
	return s.reply(w, http.StatusCreated, "Member added; agree on a new group key for the new key_epoch", c.view(user))
}

func (s *CloudServer) chatMemberRemove(w http.ResponseWriter, r *http.Request, user string) error {
	name := r.PathValue("name")
	if _, err := s.changeChat(r, user, func(c *GroupChat) error {
		if name != user && c.Members[user].Role != roleOwner {
			return fail(http.StatusForbidden, "Only the owner can remove members")
		}
		if _, ok := c.Members[name]; !ok {
			return fail(http.StatusNotFound, "Member not found")
		}
		if name == user && c.Members[user].Role == roleOwner && len(c.Members) > 1 {
			return fail(http.StatusConflict, "The owner must delete the chat or remove everyone first")
		}
		delete(c.Members, name)
		c.KeyEpoch++
		return nil
	}); err != nil {
		return err
	}
	return s.reply(w, http.StatusOK, "Member removed; the key_epoch changed", nil)
}

type cipherMessage struct {
	Ciphertext  string   `json:"ciphertext"`
	Nonce       string   `json:"nonce"`
	Attachments []string `json:"attachments"`
	KeyEpoch    int      `json:"key_epoch"`
}

// checkAttachmentsLocked lets a sender attach only files they own.
func (s *CloudServer) checkAttachmentsLocked(user string, ids []string) error {
	if len(ids) > maxAttachments {
		return fail(http.StatusBadRequest, "At most %d attachments", maxAttachments)
	}
	for _, id := range ids {
		if f := s.files[id]; f == nil || f.Owner != user {
			return fail(http.StatusNotFound, "Attachment not found among your files")
		}
	}
	return nil
}

func (s *CloudServer) chatSend(w http.ResponseWriter, r *http.Request, user string) error {
	var req cipherMessage
	if err := decodeBody(r, &req); err != nil {
		return err
	}
	if req.Ciphertext == "" || len(req.Ciphertext) > maxCiphertext || len(req.Nonce) > 256 {
		return fail(http.StatusBadRequest, "ciphertext is required and limited to %d bytes", maxCiphertext)
	}
	var m GroupMessage
	if _, err := s.changeChat(r, user, func(c *GroupChat) error {
		if req.KeyEpoch != c.KeyEpoch {
			return failData(http.StatusConflict, map[string]int{"key_epoch": c.KeyEpoch}, "The group key changed; encrypt again for the current key_epoch")
		}
		if err := s.checkAttachmentsLocked(user, req.Attachments); err != nil {
			return err
		}
		if err := s.reserveLocked(user, int64(len(req.Ciphertext))); err != nil {
			return err
		}
		m = GroupMessage{ID: c.NextID, From: user, KeyEpoch: req.KeyEpoch, Ciphertext: req.Ciphertext, Nonce: req.Nonce, Attachments: req.Attachments, SentAt: s.nowFunc().UTC()}
		c.NextID++
		old := c.Messages
		if len(old) >= maxChatMessages {
			old = old[len(old)-maxChatMessages+1:]
		}
		c.Messages = append(append(make([]GroupMessage, 0, len(old)+1), old...), m)
		return nil
	}); err != nil {
		return err
	}
	return s.reply(w, http.StatusCreated, "Message stored", m)
}

// chatMessages pages forward from ?after=N and can wait for new messages.
func (s *CloudServer) chatMessages(w http.ResponseWriter, r *http.Request, user string) error {
	after, err := queryInt(r, "after")
	if err != nil {
		return err
	}
	out := []GroupMessage{}
	epoch := 0
	var chatErr error
	if err := s.poll(r, func() bool {
		out = out[:0]
		c, err := s.chatForLocked(r.PathValue("id"), user)
		if chatErr = err; err != nil {
			return true
		}
		epoch = c.KeyEpoch
		for _, m := range c.Messages {
			if m.ID > after && m.ID > c.Members[user].Since && !s.groupMessageExpiredLocked(m, s.nowFunc()) && len(out) < maxListPage {
				out = append(out, m)
			}
		}
		return len(out) > 0
	}); err != nil {
		return err
	}
	if chatErr != nil {
		return chatErr
	}
	return s.reply(w, http.StatusOK, "Messages", map[string]interface{}{"messages": out, "key_epoch": epoch})
}

// chatAttachment serves a file to members who can see a message that carries it.
func (s *CloudServer) chatAttachment(w http.ResponseWriter, r *http.Request, user string) error {
	var f FileRecord
	if err := s.view(func() error {
		c, err := s.chatForLocked(r.PathValue("id"), user)
		if err != nil {
			return err
		}
		for _, m := range c.Messages {
			if m.ID > c.Members[user].Since && !s.groupMessageExpiredLocked(m, s.nowFunc()) && contains(m.Attachments, r.PathValue("file")) {
				if rec := s.files[r.PathValue("file")]; rec != nil && rec.Owner == m.From {
					f = *rec
					return nil
				}
			}
		}
		return fail(http.StatusNotFound, "Attachment not found")
	}); err != nil {
		return err
	}
	return s.serveFile(w, r, f)
}

// messageAttachment is the same for direct messages.
func (s *CloudServer) messageAttachment(w http.ResponseWriter, r *http.Request, user string) error {
	id, err := parsePathInt(r, "id")
	if err != nil {
		return err
	}
	var f FileRecord
	if err := s.view(func() error {
		for _, m := range s.messages {
			if int64(m.ID) != id || (m.To != user && m.From != user) || s.messageExpiredLocked(m, s.nowFunc()) || !contains(m.Attachments, r.PathValue("file")) {
				continue
			}
			if rec := s.files[r.PathValue("file")]; rec != nil && rec.Owner == m.From {
				f = *rec
				return nil
			}
		}
		return fail(http.StatusNotFound, "Attachment not found")
	}); err != nil {
		return err
	}
	return s.serveFile(w, r, f)
}

func contains(list []string, v string) bool {
	for _, x := range list {
		if x == v {
			return true
		}
	}
	return false
}

func (s *CloudServer) retentionPassedLocked(user string, sent, now time.Time) bool {
	days := s.users[user].privacy().MessageRetentionDays
	return days > 0 && !now.Before(sent.AddDate(0, 0, days))
}

// messageExpiredLocked applies the stricter retention setting of the two people in the conversation.
func (s *CloudServer) messageExpiredLocked(m E2EMessage, now time.Time) bool {
	return s.retentionPassedLocked(m.From, m.SentAt, now) || s.retentionPassedLocked(m.To, m.SentAt, now)
}

// groupMessageExpiredLocked applies the sender's setting; one member must not erase the others' words.
func (s *CloudServer) groupMessageExpiredLocked(m GroupMessage, now time.Time) bool {
	return s.retentionPassedLocked(m.From, m.SentAt, now)
}

func (s *CloudServer) purgeChatsLocked(now time.Time) bool {
	changed := false
	for id, c := range s.chats {
		kept := make([]GroupMessage, 0, len(c.Messages))
		for _, m := range c.Messages {
			if !s.groupMessageExpiredLocked(m, now) {
				kept = append(kept, m)
			}
		}
		if len(kept) != len(c.Messages) {
			n := c.clone()
			n.Messages = kept
			s.chats[id] = n
			changed = true
		}
	}
	return changed
}
