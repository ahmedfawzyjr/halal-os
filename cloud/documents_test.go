package main

import (
	"encoding/base64"
	"strings"
	"sync"
	"testing"
	"time"
)

func TestDocumentRevisionsAndConflicts(t *testing.T) {
	c := startCloud(t)
	a, b, x := c.user("aisha"), c.user("bilal"), c.user("xavier")
	d := a.want(201, "POST", "/api/v1/documents", m{"title": "Plan", "content": "one"})
	p := "/api/v1/documents/" + d.str("id")
	b.want(404, "GET", p, nil)
	b.want(404, "PUT", p, m{"base_revision": 1, "content": "x"})
	b.want(404, "GET", p+"/revisions", nil)
	b.want(404, "GET", p+"/revisions/1", nil)

	a.want(200, "POST", p+"/shares", m{"username": "bilal", "permission": "read"})
	b.want(403, "PUT", p, m{"base_revision": 1, "content": "x"})
	a.want(200, "POST", p+"/shares", m{"username": "bilal", "permission": "write"})

	b.want(200, "PUT", p, m{"base_revision": 1, "content": "two by bilal"})
	conflict := a.want(409, "PUT", p, m{"base_revision": 1, "content": "two by aisha"})
	if conflict.num("revision") != 2 || conflict.str("content") != "two by bilal" {
		t.Fatalf("a conflict must carry the current state: %v", conflict)
	}
	a.want(200, "PUT", p, m{"base_revision": 2, "title": "Plan B", "content": "three"})
	revs := a.want(200, "GET", p+"/revisions", nil).list("revisions")
	if len(revs) != 3 || revs[1].str("author") != "bilal" || revs[2].str("title") != "Plan B" {
		t.Fatalf("history: %v", revs)
	}
	if r := b.want(200, "GET", p+"/revisions/1", nil); r.str("content") != "one" {
		t.Fatalf("revision 1: %v", r)
	}
	a.want(404, "GET", p+"/revisions/99", nil)
	x.want(404, "GET", p, nil)
	b.want(403, "DELETE", p, nil)
	a.want(200, "DELETE", p+"/shares?username=bilal", nil)
	b.want(404, "GET", p, nil)
	a.want(200, "DELETE", p, nil)
	a.want(404, "GET", p, nil)
}

func TestDocumentEditing(t *testing.T) {
	c := startCloud(t)
	a := c.user("aisha")
	d := a.want(201, "POST", "/api/v1/documents", m{"title": "t", "content": "السلام عليكم world"})
	p := "/api/v1/documents/" + d.str("id")
	got := a.want(200, "PUT", p, m{"base_revision": 1, "edits": []m{{"at": 13, "delete": 5, "insert": "يا عالم"}, {"at": 0, "insert": "> "}}})
	if got.str("content") != "> السلام عليكم يا عالم" {
		t.Fatalf("edit result %q", got.str("content"))
	}
	a.want(400, "PUT", p, m{"base_revision": 2, "edits": []m{{"at": 0, "delete": 5}, {"at": 3, "insert": "x"}}})
	a.want(400, "PUT", p, m{"base_revision": 2, "edits": []m{{"at": 1, "delete": 9999}}})
	a.want(400, "PUT", p, m{"base_revision": 2, "edits": []m{{"at": -1}}})
	a.want(413, "PUT", p, m{"base_revision": 2, "content": strings.Repeat("x", maxDocBytes+1)})
}

func TestDocumentCollaborationLive(t *testing.T) {
	c := startCloud(t)
	a, b := c.user("aisha"), c.user("bilal")
	p := "/api/v1/documents/" + a.want(201, "POST", "/api/v1/documents", m{"title": "t", "content": ""}).str("id")
	a.want(200, "POST", p+"/shares", m{"username": "bilal", "permission": "write"})

	seen := make(chan string)
	go func() { seen <- b.want(200, "GET", p+"?after=1&wait=20", nil).str("content") }()
	time.Sleep(50 * time.Millisecond)
	a.want(200, "PUT", p, m{"base_revision": 1, "content": "hello"})
	if got := <-seen; got != "hello" {
		t.Fatalf("waiting reader got %q", got)
	}

	// Two people append at once, each retrying on 409. Every line must survive.
	var wg sync.WaitGroup
	for _, u := range []*account{a, b} {
		wg.Add(1)
		go func(u *account) {
			defer wg.Done()
			for i := 0; i < 10; i++ {
				for {
					cur := u.want(200, "GET", p, nil)
					code, _, _ := u.call("PUT", p, m{"base_revision": cur.num("revision"), "content": cur.str("content") + "\n" + u.name + itoa(i)})
					if code == 200 {
						break
					}
					if code != 409 {
						t.Errorf("unexpected %d", code)
						return
					}
				}
			}
		}(u)
	}
	wg.Wait()
	end := a.want(200, "GET", p, nil)
	if n := len(strings.Split(end.str("content"), "\n")); n != 21 || end.num("revision") != 22 {
		t.Fatalf("lost updates: %d lines at revision %d", n, end.num("revision"))
	}
}

func TestBookmarkSync(t *testing.T) {
	c := startCloud(t)
	a, b := c.user("aisha"), c.user("bilal")
	r := a.want(200, "POST", "/api/v1/bookmarks/sync", m{"changes": []m{
		{"id": "q", "url": "https://quran.com", "title": "Quran", "tags": []string{"deen"}},
		{"id": "s", "url": "https://sunnah.com", "title": "Sunnah"}}})
	if len(r.list("applied")) != 2 || r.num("revision") != 2 {
		t.Fatalf("first sync: %v", r)
	}
	r = a.want(200, "POST", "/api/v1/bookmarks/sync", m{"changes": []m{
		{"id": "q", "base_version": 1, "url": "https://quran.com/1", "title": "Al-Fatiha"},
		{"id": "s", "base_version": 0, "url": "https://stale.example", "title": "stale"}}})
	if len(r.list("applied")) != 1 || len(r.list("conflicts")) != 1 || r.list("conflicts")[0].str("url") != "https://sunnah.com" {
		t.Fatalf("conflict handling: %v", r)
	}
	a.want(200, "POST", "/api/v1/bookmarks/sync", m{"changes": []m{{"id": "s", "base_version": 2, "deleted": true}}})
	inc := a.want(200, "GET", "/api/v1/bookmarks?since=3", nil).list("bookmarks")
	if len(inc) != 1 || inc[0]["deleted"] != true {
		t.Fatalf("other devices must learn about the deletion: %v", inc)
	}
	if l := a.want(200, "GET", "/api/v1/bookmarks", nil).list("bookmarks"); len(l) != 1 || l[0].str("title") != "Al-Fatiha" {
		t.Fatalf("full read: %v", l)
	}
	for _, bad := range []string{"javascript:alert(1)", "file:///etc/passwd", "notaurl", ""} {
		a.want(400, "POST", "/api/v1/bookmarks/sync", m{"changes": []m{{"id": "x", "url": bad}}})
	}
	if l := b.want(200, "GET", "/api/v1/bookmarks", nil).list("bookmarks"); len(l) != 0 {
		t.Fatalf("bilal sees %v", l)
	}
}

func TestPasswordVaultSync(t *testing.T) {
	c := startCloud(t)
	a, b := c.user("aisha"), c.user("bilal")
	key := noise(9, 32) // stays on the client
	seal := func(text string) string {
		raw, err := EncryptGCM(key, []byte(text))
		if err != nil {
			t.Fatal(err)
		}
		return base64.StdEncoding.EncodeToString(raw)
	}
	a.want(404, "GET", "/api/v1/vault", nil)
	v1 := seal(`[{"site":"bank","password":"hunter2"}]`)
	a.want(200, "PUT", "/api/v1/vault", m{"base_version": 0, "blob": v1, "kdf": m{"name": "argon2id", "salt": "c2FsdA=="}})
	a.want(409, "PUT", "/api/v1/vault", m{"base_version": 0, "blob": seal("other device")})
	a.want(200, "PUT", "/api/v1/vault", m{"base_version": 1, "blob": seal("v2")})
	got := a.want(200, "GET", "/api/v1/vault", nil)
	raw, _ := base64.StdEncoding.DecodeString(got.str("blob"))
	if plain, err := DecryptGCM(key, raw); err != nil || string(plain) != "v2" || got.num("version") != 2 {
		t.Fatalf("vault round trip: %q %v", plain, err)
	}
	if old := a.want(200, "GET", "/api/v1/vault/versions/1", nil); old.str("blob") != v1 || old.obj("kdf").str("name") != "argon2id" {
		t.Fatalf("old version: %v", old)
	}
	for _, readable := range []string{"", "not base64!", base64.StdEncoding.EncodeToString([]byte(`[{"site":"bank","password":"hunter2-in-clear"}]`))} {
		a.want(422, "PUT", "/api/v1/vault", m{"base_version": 2, "blob": readable})
	}
	for i := 2; i < 14; i++ {
		a.want(200, "PUT", "/api/v1/vault", m{"base_version": i, "blob": seal("n")})
	}
	if l := a.want(200, "GET", "/api/v1/vault/versions", nil).list("versions"); len(l) != maxVaultVersions || l[0].num("version") != 5 {
		t.Fatalf("history limit: %v", l)
	}
	b.want(404, "GET", "/api/v1/vault", nil)
	b.want(404, "GET", "/api/v1/vault/versions/14", nil)
	a.want(200, "DELETE", "/api/v1/vault", nil)
	a.want(404, "GET", "/api/v1/vault", nil)
}
