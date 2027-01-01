package main

import (
	"crypto/hmac"
	"crypto/sha1"
	"encoding/base64"
	"testing"
	"time"
)

func TestCallSignalling(t *testing.T) {
	for _, kind := range []string{"voice", "video", "screen"} {
		t.Run(kind, func(t *testing.T) { exerciseCall(t, kind) })
	}
}

func exerciseCall(t *testing.T, kind string) {
	c := startCloud(t)
	a, b, x := c.user("aisha"), c.user("bilal"), c.user("stranger")
	a.want(400, "POST", "/api/v1/calls", m{"kind": "hologram", "participants": []string{"bilal"}})
	a.want(400, "POST", "/api/v1/calls", m{"kind": kind})

	ring := make(chan []result)
	go func() { ring <- b.want(200, "GET", "/api/v1/calls?wait=20", nil).list("calls") }()
	time.Sleep(50 * time.Millisecond)
	id := a.want(201, "POST", "/api/v1/calls", m{"kind": kind, "participants": []string{"bilal"}}).str("id")
	if l := <-ring; len(l) != 1 || l[0].str("id") != id || l[0].str("kind") != kind || l[0].str("owner") != "aisha" {
		t.Fatalf("bilal's phone did not ring: %v", l)
	}
	p := "/api/v1/calls/" + id
	for _, act := range []string{"/join", "/leave", "/signals"} {
		x.want(404, "POST", p+act, m{"to": "aisha", "type": "offer", "payload": "x"})
	}
	x.want(404, "GET", p+"/signals", nil)
	if l := x.want(200, "GET", "/api/v1/calls", nil).list("calls"); len(l) != 0 {
		t.Fatalf("stranger sees %v", l)
	}

	b.want(403, "POST", p+"/signals", m{"to": "aisha", "type": "offer", "payload": "x"}) // not joined yet
	b.want(200, "POST", p+"/join", nil)
	s := a.want(200, "GET", p+"/signals", nil).list("signals")
	if len(s) != 1 || s[0].str("type") != "join" || s[0].str("from") != "bilal" {
		t.Fatalf("join notice: %v", s)
	}
	seen := s[0].num("id")
	a.want(202, "POST", p+"/signals", m{"to": "bilal", "type": "offer", "payload": "sdp-offer"})
	a.want(202, "POST", p+"/signals", m{"to": "bilal", "type": "ice", "payload": "cand-a"})
	a.want(404, "POST", p+"/signals", m{"to": "stranger", "type": "offer", "payload": "x"})
	a.want(400, "POST", p+"/signals", m{"to": "bilal", "type": "join", "payload": "forged"})
	in := b.want(200, "GET", p+"/signals", nil).list("signals")
	if len(in) != 2 || in[0].str("payload") != "sdp-offer" || in[1].str("payload") != "cand-a" || in[0].str("from") != "aisha" {
		t.Fatalf("bilal's mailbox: %v", in)
	}
	if again := b.want(200, "GET", p+"/signals", nil).list("signals"); len(again) != 2 {
		t.Fatal("unacknowledged signals were lost")
	}
	if rest := b.want(200, "GET", p+"/signals?after="+itoa(in[1].num("id")), nil).list("signals"); len(rest) != 0 {
		t.Fatalf("acknowledged signals came back: %v", rest)
	}
	ans := make(chan []result)
	go func() {
		ans <- a.want(200, "GET", p+"/signals?wait=20&after="+itoa(seen), nil).list("signals")
	}()
	time.Sleep(50 * time.Millisecond)
	b.want(202, "POST", p+"/signals", m{"to": "aisha", "type": "answer", "payload": "sdp-answer"})
	if l := <-ans; len(l) != 1 || l[0].str("payload") != "sdp-answer" {
		t.Fatalf("answer: %v", l)
	}
	a.want(200, "POST", p+"/leave", nil)
	b.want(404, "GET", p+"/signals", nil)

	// A group call rings the chat's members and nobody else; an idle room expires.
	chat := a.want(201, "POST", "/api/v1/chats", m{"name": "g", "members": []string{"bilal"}}).str("id")
	x.want(404, "POST", "/api/v1/calls", m{"kind": kind, "chat_id": chat})
	a.want(201, "POST", "/api/v1/calls", m{"kind": kind, "chat_id": chat})
	if l := b.want(200, "GET", "/api/v1/calls", nil).list("calls"); len(l) != 1 {
		t.Fatalf("group call: %v", l)
	}
	c.clock.advance(callIdleTTL + time.Minute)
	if l := b.want(200, "GET", "/api/v1/calls", nil).list("calls"); len(l) != 0 {
		t.Fatalf("idle call: %v", l)
	}
}

func TestICEServers(t *testing.T) {
	t.Setenv("HALAL_STUN_URLS", "stun:stun.example.org")
	t.Setenv("HALAL_TURN_URLS", "turn:turn.example.org?transport=udp, turns:turn.example.org")
	t.Setenv("HALAL_TURN_SECRET", "shared")
	c := startCloud(t)
	l := c.user("aisha").want(200, "GET", "/api/v1/calls/ice-servers", nil).list("ice_servers")
	if len(l) != 2 || len(l[1]["urls"].([]interface{})) != 2 {
		t.Fatalf("ice servers: %v", l)
	}
	h := hmac.New(sha1.New, []byte("shared"))
	h.Write([]byte(l[1].str("username")))
	if l[1].str("credential") != base64.StdEncoding.EncodeToString(h.Sum(nil)) {
		t.Fatal("credential does not follow coturn's scheme")
	}
}

func TestDeviceMeshStaysInsideTheAccount(t *testing.T) {
	c := startCloud(t)
	a, b := c.user("aisha"), c.user("bilal")
	a.want(200, "POST", "/api/v1/p2p/peers", m{"peer_id": "laptop", "address": "10.0.0.5"})
	a.want(200, "POST", "/api/v1/p2p/signal", m{"to_peer_id": "laptop", "payload": "x"})
	if l := b.want(200, "GET", "/api/v1/p2p/peers", nil).list("peers"); len(l) != 0 {
		t.Fatalf("bilal sees %v", l)
	}
	if l := b.want(200, "GET", "/api/v1/p2p/signal?peer_id=laptop", nil).list("signals"); len(l) != 0 {
		t.Fatalf("bilal reads %v", l)
	}
	if l := a.want(200, "GET", "/api/v1/p2p/signal?peer_id=laptop", nil).list("signals"); len(l) != 1 {
		t.Fatalf("aisha reads %v", l)
	}
}
