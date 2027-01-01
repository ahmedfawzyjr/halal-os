package main

import (
	"archive/zip"
	"bytes"
	"encoding/base64"
	"encoding/json"
	"io"
	"io/fs"
	"os"
	"path/filepath"
	"strings"
	"testing"
	"time"
)

func TestPrivacySettingsAreEnforced(t *testing.T) {
	c := startCloud(t)
	a, b := c.user("aisha"), c.user("bilal")
	a.want(200, "PATCH", "/api/v1/profile", m{"display_name": "Aisha", "email": "aisha@example.org"})
	b.want(404, "GET", "/api/v1/users/aisha", nil) // private until the user says otherwise
	set := func(v m) { t.Helper(); a.want(200, "PATCH", "/api/v1/privacy/settings", v) }
	set(m{"discoverable": true, "show_email": true})
	if p := b.want(200, "GET", "/api/v1/users/aisha", nil); p.str("display_name") != "Aisha" || p["email"] != nil {
		t.Fatalf("an unverified address must not be shown: %v", p)
	}
	a.want(400, "PATCH", "/api/v1/privacy/settings", m{"discoverabel": false})
	a.want(400, "PATCH", "/api/v1/privacy/settings", m{"allow_messages_from": "friends"})

	team := b.want(201, "POST", "/api/v1/accounts", m{"kind": "family", "name": "F"}).str("id")
	f := b.upload("x.txt", []byte("x")).str("id")
	try := func(code int) {
		t.Helper()
		b.want(code, "POST", "/api/v1/messages/send", m{"to": "aisha", "ciphertext": "x"})
		b.want(code, "POST", "/api/v1/chats", m{"name": "g", "members": []string{"aisha"}})
		b.want(code, "POST", "/api/v1/calls", m{"kind": "voice", "participants": []string{"aisha"}})
		if code == 201 {
			code = 200
		}
		b.want(code, "POST", "/api/v1/files/"+f+"/shares", m{"username": "aisha"})
	}
	try(201)
	set(m{"allow_messages_from": "accounts", "allow_shares_from": "accounts"})
	try(403)
	inv := b.want(201, "POST", "/api/v1/accounts/"+team+"/invitations", m{"username": "aisha"}).str("id")
	a.want(200, "POST", "/api/v1/invitations/"+inv+"/accept", nil)
	try(201)
	set(m{"allow_messages_from": "nobody", "allow_shares_from": "nobody", "allow_invites_from": "nobody"})
	try(403)
	team2 := b.want(201, "POST", "/api/v1/accounts", m{"kind": "family", "name": "F2"}).str("id")
	b.want(403, "POST", "/api/v1/accounts/"+team2+"/invitations", m{"username": "aisha"})

	// Encrypted-only sync.
	set(m{"require_encrypted_sync": true})
	a.want(422, "POST", "/api/v1/sync/push", m{"data_type": "notes", "payload": "readable"})
	h := computeBlockHash("d", "notes", "h", "readable")
	r := a.want(200, "POST", "/api/v1/sync/mesh", m{"blocks": []m{{"device_id": "d", "data_type": "notes", "data_hash": "h", "payload": "readable", "block_hash": h}}})
	if len(r["accepted_blocks"].([]interface{})) != 0 {
		t.Fatal("mesh sync bypasses the setting")
	}
	sealed, _ := EncryptGCM(noise(1, 32), []byte("readable"))
	a.want(200, "POST", "/api/v1/sync/push", m{"data_type": "notes", "payload": base64.StdEncoding.EncodeToString(sealed)})
	if l := a.want(200, "GET", "/api/v1/privacy/activity", nil).list("events"); len(l) != 4 {
		t.Fatalf("activity: %v", l)
	}
}

func TestMessageRetention(t *testing.T) {
	c := startCloud(t)
	a, b := c.user("aisha"), c.user("bilal")
	chat := b.want(201, "POST", "/api/v1/chats", m{"name": "g", "members": []string{"aisha"}}).str("id")
	send := func() {
		a.want(201, "POST", "/api/v1/messages/send", m{"to": "bilal", "ciphertext": "dm"})
		for _, u := range []*account{a, b} {
			u.want(201, "POST", "/api/v1/chats/"+chat+"/messages", m{"ciphertext": "from " + u.name, "key_epoch": 1})
		}
	}
	send()
	a.want(200, "PATCH", "/api/v1/privacy/settings", m{"message_retention_days": 1})
	c.clock.advance(23 * time.Hour)
	if n := len(b.want(200, "GET", "/api/v1/messages/inbox", nil).list("messages")); n != 1 {
		t.Fatalf("too early: %d", n)
	}
	c.clock.advance(30 * time.Minute)
	c.clock.advance(31 * time.Minute)
	b.token = c.anon().want(200, "POST", "/api/v1/auth/login", m{"username": "bilal", "password": testPassword}).str("token")
	check := func() {
		t.Helper()
		if n := len(b.want(200, "GET", "/api/v1/messages/inbox", nil).list("messages")); n != 0 {
			t.Fatalf("expired message still readable")
		}
		if l := b.want(200, "GET", "/api/v1/chats/"+chat+"/messages", nil).list("messages"); len(l) != 1 || l[0].str("from") != "bilal" {
			t.Fatalf("group: %v", l)
		}
	}
	check() // hidden at once
	c.srv.runMaintenance()
	check() // and then gone from the disk
	raw, _ := os.ReadFile(c.srv.statePath("chats"))
	if bytes.Contains(raw, []byte("from aisha")) || len(c.srv.messages) != 0 {
		t.Fatal("expired messages were not removed")
	}
}

func TestDataExport(t *testing.T) {
	c := startCloud(t)
	a, b := c.user("aisha"), c.user("bilal")
	content := noise(20, chunkSize+50)
	a.upload("docs/thesis.pdf", content)
	a.want(200, "POST", "/api/v1/sync/push", m{"data_type": "notes", "payload": "my note"})
	a.want(201, "POST", "/api/v1/documents", m{"title": "Essay", "content": "my essay"})
	a.want(200, "POST", "/api/v1/bookmarks/sync", m{"changes": []m{{"id": "1", "url": "https://quran.com", "title": "<Quran>"}}})
	a.want(201, "POST", "/api/v1/messages/send", m{"to": "bilal", "ciphertext": "sealed"})
	b.want(200, "POST", "/api/v1/sync/push", m{"data_type": "notes", "payload": "bilal's secret"})

	resp, out := a.raw("GET", "/api/v1/privacy/export", nil)
	if resp.StatusCode != 200 || resp.Header.Get("Content-Type") != "application/zip" {
		t.Fatalf("export: %d %v", resp.StatusCode, resp.Header)
	}
	z, err := zip.NewReader(bytes.NewReader(out), int64(len(out)))
	if err != nil {
		t.Fatal(err)
	}
	got, all := map[string][]byte{}, []byte{}
	for _, f := range z.File {
		r, err := f.Open()
		if err != nil {
			t.Fatal(err)
		}
		raw, err := io.ReadAll(r)
		if err != nil {
			t.Fatal(err)
		}
		got[f.Name], all = raw, append(all, raw...)
	}
	if !bytes.Equal(got["files/docs/thesis.pdf"], content) {
		t.Fatal("file content is missing")
	}
	for name, want := range map[string]string{"sync.json": "my note", "documents.json": "my essay", "messages.json": "sealed", "profile.json": "aisha", "bookmarks.html": "&lt;Quran&gt;", "files.json": "thesis.pdf"} {
		if !bytes.Contains(got[name], []byte(want)) {
			t.Errorf("%s lacks %q:\n%s", name, want, got[name])
		}
	}
	c.srv.mu.RLock()
	rec := c.srv.users["aisha"]
	c.srv.mu.RUnlock()
	for _, secret := range []string{"bilal's secret", rec.HashHex, rec.SaltHex, rec.TokenEpoch} {
		if bytes.Contains(all, []byte(secret)) {
			t.Errorf("export contains %q", secret)
		}
	}
	var inv []result
	for _, x := range a.want(200, "GET", "/api/v1/privacy/data", nil).list("categories") {
		inv = append(inv, x)
		if x.str("category") == "files" && x.num("records") != 1 {
			t.Errorf("inventory: %v", x)
		}
	}
	if len(inv) < 10 {
		t.Fatalf("inventory: %v", inv)
	}
}

func TestAccountDeletionRemovesEverything(t *testing.T) {
	c := startCloud(t)
	const name = "zz-aisha-zz" // distinctive, so that the data directory can be searched for it
	a, b := c.user(name), c.user("bilal")
	a.upload("f.txt", []byte("f"))
	shared := b.upload("b.txt", []byte("b")).str("id")
	b.want(200, "POST", "/api/v1/files/"+shared+"/shares", m{"username": name})
	a.want(200, "POST", "/api/v1/sync/push", m{"data_type": "notes", "payload": "n"})
	a.want(200, "POST", "/api/v1/storage/backup", nil)
	a.want(201, "POST", "/api/v1/backups", nil)
	a.want(200, "PUT", "/api/v1/backups/schedule", m{"enabled": true})
	a.want(201, "POST", "/api/v1/messages/send", m{"to": "bilal", "ciphertext": "x"})
	b.want(201, "POST", "/api/v1/messages/send", m{"to": name, "ciphertext": "y"})
	ch := a.want(201, "POST", "/api/v1/channels", m{"name": "C"}).str("id")
	a.want(201, "POST", "/api/v1/channels/post", m{"channel_id": ch, "content": "post"})
	chat := a.want(201, "POST", "/api/v1/chats", m{"name": "g", "members": []string{"bilal"}}).str("id")
	a.want(201, "POST", "/api/v1/chats/"+chat+"/messages", m{"ciphertext": "z", "key_epoch": 1})
	d := b.want(201, "POST", "/api/v1/documents", m{"title": "t", "content": "1"}).str("id")
	b.want(200, "POST", "/api/v1/documents/"+d+"/shares", m{"username": name, "permission": "write"})
	a.want(200, "PUT", "/api/v1/documents/"+d, m{"base_revision": 1, "content": "2"})
	team := a.want(201, "POST", "/api/v1/accounts", m{"kind": "family", "name": "F"}).str("id")
	inv := a.want(201, "POST", "/api/v1/accounts/"+team+"/invitations", m{"username": "bilal"}).str("id")
	b.want(200, "POST", "/api/v1/invitations/"+inv+"/accept", nil)
	a.want(201, "POST", "/api/v1/accounts", m{"kind": "family", "name": "alone"})
	a.want(200, "POST", "/api/v1/bookmarks/sync", m{"changes": []m{{"id": "1", "url": "https://a.example"}}})
	a.want(201, "POST", "/api/v1/oidc/clients", m{"name": "App", "redirect_uris": []string{"https://a.example/cb"}})
	a.want(200, "POST", "/api/v1/p2p/peers", m{"peer_id": "p1"})
	a.want(201, "POST", "/api/v1/calls", m{"kind": "voice", "participants": []string{"bilal"}})

	del := "/api/v1/privacy/delete-account"
	a.want(400, "POST", del, m{"password": testPassword})
	a.want(401, "POST", del, m{"password": "wrong", "confirm": name})
	a.want(200, "POST", del, m{"password": testPassword, "confirm": name})

	c.srv.mu.RLock()
	state, _ := json.Marshal(c.srv.stateFiles())
	subjectDirs, _ := os.ReadDir(c.srv.objectsDir())
	c.srv.mu.RUnlock()
	if bytes.Contains(state, []byte(name)) {
		t.Errorf("memory still names the user: %s", state)
	}
	if len(subjectDirs) != 1 {
		t.Errorf("object directories: %v", subjectDirs)
	}
	_ = filepath.WalkDir(c.dir, func(p string, e fs.DirEntry, err error) error {
		if err == nil && !e.IsDir() {
			if raw, _ := os.ReadFile(p); bytes.Contains(raw, []byte(name)) || strings.Contains(p, "bak-") {
				t.Errorf("%s outlives the account", p)
			}
		}
		return nil
	})

	a.want(401, "GET", "/api/v1/profile", nil)
	c.anon().want(401, "POST", "/api/v1/auth/login", m{"username": name, "password": testPassword})
	// What others share goes on without the user.
	if tm := b.want(200, "GET", "/api/v1/accounts/"+team, nil); tm.str("role") != "owner" {
		t.Errorf("team: %v", tm)
	}
	if l := b.want(200, "GET", "/api/v1/documents/"+d+"/revisions", nil).list("revisions"); l[1].str("author") != deletedUserTag {
		t.Errorf("revisions: %v", l)
	}
	if g := b.want(200, "GET", "/api/v1/chats/"+chat, nil); g.num("key_epoch") != 2 {
		t.Errorf("chat: %v", g)
	}
	// Someone else who takes the name gets a new, empty account, and old tokens stay dead.
	n := c.user(name)
	if l := n.want(200, "GET", "/api/v1/files", nil).list("files"); len(l) != 0 {
		t.Errorf("new account inherited %v", l)
	}
	if l := n.want(200, "GET", "/api/v1/files?shared=true", nil).list("files"); len(l) != 0 {
		t.Errorf("new account inherited shares %v", l)
	}
	a.want(401, "GET", "/api/v1/profile", nil)
}
