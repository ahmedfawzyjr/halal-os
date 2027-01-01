package main

import (
	"bytes"
	"crypto/ecdh"
	"crypto/ed25519"
	"crypto/rand"
	"crypto/sha256"
	"encoding/base64"
	"io/fs"
	"os"
	"path/filepath"
	"testing"
	"time"
)

func TestPrivateGroupChat(t *testing.T) {
	c := startCloud(t)
	o, a, x := c.user("owner"), c.user("aisha"), c.user("stranger")
	o.want(404, "POST", "/api/v1/chats", m{"name": "g", "members": []string{"nobody"}})
	id := o.want(201, "POST", "/api/v1/chats", m{"name": "Halaqa", "members": []string{"aisha"}}).str("id")
	p := "/api/v1/chats/" + id
	o.want(201, "POST", p+"/messages", m{"ciphertext": "c1", "nonce": "n", "key_epoch": 1})
	if l := a.want(200, "GET", p+"/messages", nil).list("messages"); len(l) != 1 || l[0].str("ciphertext") != "c1" {
		t.Fatalf("messages: %v", l)
	}
	for _, r := range [][2]string{{"GET", p}, {"GET", p + "/messages"}, {"POST", p + "/messages"}, {"DELETE", p}, {"DELETE", p + "/members/aisha"}, {"GET", p + "/attachments/f"}} {
		x.want(404, r[0], r[1], m{"ciphertext": "x", "key_epoch": 1})
	}
	x.want(404, "POST", p+"/members", m{"username": "stranger"})
	a.want(403, "POST", p+"/members", m{"username": "stranger"})
	a.want(403, "DELETE", p, nil)

	// A new member sees only what comes after joining, and everybody must move to a new key.
	o.want(201, "POST", p+"/members", m{"username": "stranger"})
	if l := x.want(200, "GET", p+"/messages", nil).list("messages"); len(l) != 0 {
		t.Fatalf("new member reads history: %v", l)
	}
	if r := a.want(409, "POST", p+"/messages", m{"ciphertext": "old key", "key_epoch": 1}); r.num("key_epoch") != 2 {
		t.Fatalf("stale key: %v", r)
	}
	got := make(chan int)
	go func() {
		got <- len(x.want(200, "GET", p+"/messages?after=1&wait=20", nil).list("messages"))
	}()
	time.Sleep(50 * time.Millisecond)
	a.want(201, "POST", p+"/messages", m{"ciphertext": "c2", "key_epoch": 2})
	if n := <-got; n != 1 {
		t.Fatalf("live delivery: %d", n)
	}
	// Removal takes effect immediately.
	a.want(403, "DELETE", p+"/members/stranger", nil)
	o.want(200, "DELETE", p+"/members/stranger", nil)
	x.want(404, "GET", p+"/messages", nil)
	x.want(404, "POST", p+"/messages", m{"ciphertext": "x", "key_epoch": 3})
	o.want(409, "DELETE", p+"/members/owner", nil)
	a.want(200, "DELETE", p+"/members/aisha", nil)
	a.want(404, "GET", p, nil)
	o.want(200, "DELETE", p, nil)
}

func TestMessageFileSharing(t *testing.T) {
	c := startCloud(t)
	a, b, x := c.user("aisha"), c.user("bilal"), c.user("stranger")
	key := noise(30, 32)
	sealed, _ := EncryptGCM(key, []byte("family photo"))
	f := a.upload("outbox/1.bin", sealed).str("id")
	b.want(404, "GET", "/api/v1/files/"+f+"/content", nil)
	b.want(404, "POST", "/api/v1/messages/send", m{"to": "aisha", "ciphertext": "x", "attachments": []string{f}}) // not bilal's to give

	msg := a.want(201, "POST", "/api/v1/messages/send", m{"to": "bilal", "ciphertext": "x", "attachments": []string{f}})
	p := "/api/v1/messages/" + itoa(msg.num("id")) + "/attachments/"
	resp, got := b.raw("GET", p+f, nil)
	if plain, err := DecryptGCM(key, got); resp.StatusCode != 200 || err != nil || string(plain) != "family photo" {
		t.Fatalf("attachment: %d %v", resp.StatusCode, err)
	}
	x.want(404, "GET", p+f, nil)
	b.want(404, "GET", p+a.upload("private.txt", []byte("p")).str("id"), nil)

	chat := a.want(201, "POST", "/api/v1/chats", m{"name": "g", "members": []string{"bilal"}}).str("id")
	g := "/api/v1/chats/" + chat
	b.want(404, "GET", g+"/attachments/"+f, nil) // not posted there yet
	b.want(404, "POST", g+"/messages", m{"ciphertext": "x", "key_epoch": 1, "attachments": []string{f}})
	a.want(201, "POST", g+"/messages", m{"ciphertext": "x", "key_epoch": 1, "attachments": []string{f}})
	if resp, got := b.raw("GET", g+"/attachments/"+f, nil); resp.StatusCode != 200 || !bytes.Equal(got, sealed) {
		t.Fatalf("group attachment: %d", resp.StatusCode)
	}
	x.want(404, "GET", g+"/attachments/"+f, nil)
	a.want(200, "DELETE", g+"/members/bilal", nil)
	b.want(404, "GET", g+"/attachments/"+f, nil)
}

// TestEndToEndEncryptedMessage plays both clients: keys are agreed through the published bundle, and the
// server never holds anything that decrypts or contains the text.
func TestEndToEndEncryptedMessage(t *testing.T) {
	c := startCloud(t)
	a, b := c.user("aisha"), c.user("bilal")
	b64 := base64.StdEncoding.EncodeToString
	x25519 := func() *ecdh.PrivateKey {
		k, err := ecdh.X25519().GenerateKey(rand.Reader)
		if err != nil {
			t.Fatal(err)
		}
		return k
	}
	idPub, idPriv, _ := ed25519.GenerateKey(nil)
	pre, ot1, ot2 := x25519(), x25519(), x25519()
	bundle := m{"identity_key": b64(idPub), "signed_prekey": b64(pre.PublicKey().Bytes()),
		"signature":     b64(ed25519.Sign(idPriv, pre.PublicKey().Bytes())),
		"one_time_keys": []string{b64(ot1.PublicKey().Bytes()), b64(ot2.PublicKey().Bytes())}}
	bad := m{}
	for k, v := range bundle {
		bad[k] = v
	}
	bad["signed_prekey"] = b64(ot1.PublicKey().Bytes())
	a.want(404, "GET", "/api/v1/users/bilal/keys", nil)
	b.want(422, "PUT", "/api/v1/keys", bad)
	b.want(200, "PUT", "/api/v1/keys", bundle)

	derive := func(shared ...[]byte) []byte {
		sum := sha256.Sum256(append([]byte("test-x3dh"), bytes.Join(shared, nil)...))
		return sum[:]
	}
	dh := func(k *ecdh.PrivateKey, pub string) []byte {
		raw, _ := base64.StdEncoding.DecodeString(pub)
		p, err := ecdh.X25519().NewPublicKey(raw)
		if err != nil {
			t.Fatal(err)
		}
		s, err := k.ECDH(p)
		if err != nil {
			t.Fatal(err)
		}
		return s
	}
	got := a.want(200, "GET", "/api/v1/users/bilal/keys", nil)
	preRaw, _ := base64.StdEncoding.DecodeString(got.str("signed_prekey"))
	sig, _ := base64.StdEncoding.DecodeString(got.str("signature"))
	if !ed25519.Verify(idPub, preRaw, sig) {
		t.Fatal("prekey signature")
	}
	eph := x25519()
	const text = "meet after maghrib at the masjid"
	ct, err := EncryptGCM(derive(dh(eph, got.str("signed_prekey")), dh(eph, got.str("one_time_key"))), []byte(text))
	if err != nil {
		t.Fatal(err)
	}
	a.want(201, "POST", "/api/v1/messages/send", m{"to": "bilal", "ciphertext": b64(ct), "nonce": b64(eph.PublicKey().Bytes())})
	in := b.want(200, "GET", "/api/v1/messages/inbox", nil).list("messages")[0]
	raw, _ := base64.StdEncoding.DecodeString(in.str("ciphertext"))
	plain, err := DecryptGCM(derive(dh(pre, in.str("nonce")), dh(ot1, in.str("nonce"))), raw)
	if err != nil || string(plain) != text {
		t.Fatalf("bilal decrypts: %q %v", plain, err)
	}
	_ = filepath.WalkDir(c.dir, func(p string, d fs.DirEntry, err error) error {
		if err == nil && !d.IsDir() {
			if raw, _ := os.ReadFile(p); bytes.Contains(raw, []byte(text)) {
				t.Errorf("plaintext in %s", p)
			}
		}
		return nil
	})
	// One-time keys are handed out once, then run out without blocking anyone.
	two := a.want(200, "GET", "/api/v1/users/bilal/keys", nil)
	three := a.want(200, "GET", "/api/v1/users/bilal/keys", nil)
	if two.str("one_time_key") != b64(ot2.PublicKey().Bytes()) || three["one_time_key"] != nil {
		t.Fatalf("one-time keys: %v %v", two, three)
	}
}
