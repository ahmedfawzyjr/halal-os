package main

import (
	"fmt"
	"time"
)

// E2EMessage represents an end-to-end encrypted direct message (server never sees plaintext).
type E2EMessage struct {
	ID         int       `json:"id"`
	From       string    `json:"from"`
	To         string    `json:"to"`
	Ciphertext string    `json:"ciphertext"`
	Nonce      string    `json:"nonce"`
	SentAt     time.Time `json:"sent_at"`

	Attachments []string `json:"attachments,omitempty"`
}

// ChannelPost represents a message posted to an Islamic community channel.
type ChannelPost struct {
	Author   string    `json:"author"`
	Content  string    `json:"content"`
	PostedAt time.Time `json:"posted_at"`
}

// CommunityChannel represents a topic-based community channel.
type CommunityChannel struct {
	ID          string        `json:"id"`
	Name        string        `json:"name"`
	Description string        `json:"description"`
	CreatedBy   string        `json:"created_by"`
	Posts       []ChannelPost `json:"posts"`
}

func makeChannelID(name string, n int) string {
	return fmt.Sprintf("ch-%d-%d", n+1, len(name))
}
