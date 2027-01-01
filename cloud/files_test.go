package main

import (
	"bytes"
	"io/fs"
	"net/http"
	"os"
	"path/filepath"
	"strings"
	"sync"
	"testing"
	"time"
)

func objectFiles(t *testing.T, c *cloud) (n int, bytesOnDisk int64) {
	t.Helper()
	_ = filepath.WalkDir(c.srv.objectsDir(), func(p string, d fs.DirEntry, err error) error {
		if err == nil && !d.IsDir() {
			info, _ := d.Info()
			n++
			bytesOnDisk += info.Size()
		}
		return nil
	})
	return
}

func TestFileUploadDownloadListDelete(t *testing.T) {
	c := startCloud(t)
	a, b := c.user("aisha"), c.user("bilal")
	content := noise(1, 2*chunkSize+12345)
	f := a.upload("photos/hajj.bin", content)
	if f.num("size") != len(content) || f.num("version") != 1 {
		t.Fatalf("unexpected record: %v", f)
	}
	if !bytes.Equal(a.download(f.str("id")), content) {
		t.Fatal("downloaded content differs")
	}
	if l := a.want(200, "GET", "/api/v1/files?prefix=photos/", nil).list("files"); len(l) != 1 {
		t.Fatalf("list: %v", l)
	}

	// Another account sees nothing and can change nothing.
	id := f.str("id")
	if l := b.want(200, "GET", "/api/v1/files", nil).list("files"); len(l) != 0 {
		t.Fatalf("bilal sees %v", l)
	}
	b.want(404, "GET", "/api/v1/files/"+id, nil)
	b.want(404, "GET", "/api/v1/files/"+id+"/content", nil)
	b.want(404, "PUT", "/api/v1/files/"+id+"/content", m{})
	b.want(404, "DELETE", "/api/v1/files/"+id, nil)
	b.want(404, "PATCH", "/api/v1/files/"+id, m{"path": "mine"})
	b.want(404, "POST", "/api/v1/files/"+id+"/shares", m{"username": "bilal"})
	b.want(404, "POST", "/api/v1/files/"+id+"/links", m{})

	// Nothing readable is on disk.
	plain := []byte("the quick brown fox writes a private diary entry")
	a.upload("diary.txt", plain)
	_ = filepath.WalkDir(c.dir, func(p string, d fs.DirEntry, err error) error {
		if err == nil && !d.IsDir() {
			if raw, _ := os.ReadFile(p); bytes.Contains(raw, plain) {
				t.Errorf("plaintext in %s", p)
			}
		}
		return nil
	})

	// State survives a restart.
	again := openCloud(t, c.dir)
	a2 := &account{c: again, name: "aisha", token: a.token}
	if !bytes.Equal(a2.download(id), content) {
		t.Fatal("content lost after restart")
	}

	a.want(200, "DELETE", "/api/v1/files/"+id, nil)
	a.want(404, "GET", "/api/v1/files/"+id+"/content", nil)
	if n, _ := objectFiles(t, c); n != 1 {
		t.Fatalf("deleted content is still on disk: %d chunks", n)
	}
}

func TestFilePathsCannotTraverse(t *testing.T) {
	c := startCloud(t)
	a := c.user("aisha")
	for _, p := range []string{"", "/etc/passwd", "../x", "a/../../x", "a//b", "a/.", `a\..\b`, "C:/x", "a%00b", "a%0Ab", strings.Repeat("a", 300)} {
		resp, _ := a.raw("PUT", "/api/v1/files?path="+p, []byte("x"))
		if resp.StatusCode != 400 {
			t.Errorf("path %q: want 400, got %d", p, resp.StatusCode)
		}
	}
	if _, err := c.srv.readChunk("x", ChunkRef{H: "../../users.json"}); err == nil {
		t.Error("chunk names must be hashes")
	}
}

func TestStorageDeduplication(t *testing.T) {
	c := startCloud(t)
	a, b := c.user("aisha"), c.user("bilal")
	shared, tail := noise(2, 3*chunkSize), noise(3, 100)
	a.upload("one.bin", shared)
	one, _ := objectFiles(t, c)
	f2 := a.upload("two.bin", append(append([]byte{}, shared...), tail...))
	if n, _ := objectFiles(t, c); one != 3 || n != 4 {
		t.Fatalf("want 3 then 4 chunks, got %d then %d", one, n)
	}
	u := a.want(200, "GET", "/api/v1/storage/usage", nil)
	if u.num("file_bytes") != 6*chunkSize+100 || u.num("stored_chunk_bytes") != 3*chunkSize+100 {
		t.Fatalf("usage: %v", u)
	}
	// Deleting one copy keeps the content the other still needs.
	id := a.want(200, "GET", "/api/v1/files?prefix=one", nil).list("files")[0].str("id")
	a.want(200, "DELETE", "/api/v1/files/"+id, nil)
	if got := a.download(f2.str("id")); !bytes.Equal(got[:len(shared)], shared) {
		t.Fatal("shared chunks were collected too early")
	}
	// Deduplication stops at the account border, so it cannot tell bilal what aisha has.
	b.upload("same.bin", shared)
	if n, _ := objectFiles(t, c); n != 7 {
		t.Fatalf("want 7 chunks, got %d", n)
	}
}

func TestStorageQuota(t *testing.T) {
	c := startCloud(t)
	c.srv.defaultQuota = 2*chunkSize + 1000
	a, b := c.user("aisha"), c.user("bilal")
	a.upload("ok.bin", noise(4, 2*chunkSize))
	resp, out := a.raw("PUT", "/api/v1/files?path=toomuch.bin", noise(5, chunkSize))
	if resp.StatusCode != 413 || !strings.Contains(string(out), "quota") {
		t.Fatalf("want 413, got %d %s", resp.StatusCode, out)
	}
	if n, _ := objectFiles(t, c); n != 2 {
		t.Fatalf("a refused upload left chunks behind: %d", n)
	}
	a.upload("copy.bin", noise(4, 2*chunkSize)) // a duplicate costs nothing
	// Every kind of stored record counts.
	a.want(413, "POST", "/api/v1/sync/push", m{"data_type": "notes", "payload": strings.Repeat("x", 2000)})
	a.want(413, "POST", "/api/v1/documents", m{"title": "t", "content": strings.Repeat("x", 2000)})
	a.want(413, "POST", "/api/v1/messages/send", m{"to": "bilal", "ciphertext": strings.Repeat("x", 2000)})
	b.upload("mine.bin", noise(6, chunkSize)) // and other accounts are not affected
}

func TestParallelUploadsAndDeletes(t *testing.T) {
	c := startCloud(t)
	a := c.user("aisha")
	content := noise(7, chunkSize+10)
	var wg sync.WaitGroup
	for i := 0; i < 8; i++ {
		wg.Add(1)
		go func(i int) {
			defer wg.Done()
			name := string(rune('a'+i)) + ".bin"
			for j := 0; j < 4; j++ {
				id := a.upload(name, content).str("id")
				if !bytes.Equal(a.download(id), content) {
					t.Error("content mismatch")
				}
				if j < 3 {
					a.want(200, "DELETE", "/api/v1/files/"+id, nil)
				}
			}
		}(i)
	}
	wg.Wait()
	if n, _ := objectFiles(t, c); n != 2 {
		t.Fatalf("want 2 chunks, got %d", n)
	}
}

func TestMediaStreamingRanges(t *testing.T) {
	c := startCloud(t)
	a := c.user("aisha")
	content := noise(8, 2*chunkSize+500)
	f := a.upload("khutbah.mp4", content, "Content-Type", "video/mp4")
	url := "/api/v1/files/" + f.str("id") + "/content"
	for spec, want := range map[string][]byte{
		"bytes=0-99":            content[:100],
		"bytes=1048570-1048589": content[1048570:1048590], // across a chunk border
		"bytes=-500":            content[len(content)-500:],
		"bytes=2097152-":        content[2*chunkSize:],
	} {
		resp, out := a.raw("GET", url, nil, "Range", spec)
		if resp.StatusCode != http.StatusPartialContent || !bytes.Equal(out, want) {
			t.Errorf("%s: status %d, %d bytes", spec, resp.StatusCode, len(out))
		}
	}
	resp, _ := a.raw("GET", url, nil, "Range", "bytes=99999999-")
	if resp.StatusCode != http.StatusRequestedRangeNotSatisfiable {
		t.Errorf("out of range: got %d", resp.StatusCode)
	}
	resp, _ = a.raw("HEAD", url, nil)
	if resp.Header.Get("Accept-Ranges") != "bytes" || resp.Header.Get("Content-Type") != "video/mp4" || resp.ContentLength != int64(len(content)) {
		t.Errorf("HEAD headers: %v", resp.Header)
	}
	resp, _ = a.raw("GET", url, nil, "If-None-Match", resp.Header.Get("ETag"))
	if resp.StatusCode != http.StatusNotModified {
		t.Errorf("If-None-Match: got %d", resp.StatusCode)
	}
	// Uploaded HTML must never run on this origin.
	page := a.upload("x.html", []byte("<script>alert(1)</script>"), "Content-Type", "text/html")
	resp, _ = a.raw("GET", "/api/v1/files/"+page.str("id")+"/content", nil)
	if !strings.HasPrefix(resp.Header.Get("Content-Disposition"), "attachment") || !strings.Contains(resp.Header.Get("Content-Security-Policy"), "sandbox") {
		t.Errorf("active content headers: %v", resp.Header)
	}
}

func TestFileSyncFeedAndConflicts(t *testing.T) {
	c := startCloud(t)
	a, b := c.user("aisha"), c.user("bilal")
	v1 := a.upload("notes.txt", []byte("one"))
	a.upload("other.txt", []byte("other"))
	feed := a.want(200, "GET", "/api/v1/files/changes?since=0", nil)
	if len(feed.list("changes")) != 2 {
		t.Fatalf("feed: %v", feed)
	}
	since := feed.num("next")
	// Two devices write over the same version: the second is told.
	tag := etag(v1.str("sha256"))
	a.upload("notes.txt", []byte("two"), "If-Match", tag)
	if resp, _ := a.raw("PUT", "/api/v1/files?path=notes.txt", []byte("three"), "If-Match", tag); resp.StatusCode != 412 {
		t.Fatalf("stale write: got %d", resp.StatusCode)
	}
	if resp, _ := a.raw("PUT", "/api/v1/files?path=notes.txt", []byte("x"), "If-None-Match", "*"); resp.StatusCode != 412 {
		t.Fatalf("create over existing: got %d", resp.StatusCode)
	}
	a.want(200, "PATCH", "/api/v1/files/"+v1.str("id"), m{"path": "renamed.txt"})
	got := map[string]bool{}
	for _, ch := range a.want(200, "GET", "/api/v1/files/changes?since="+itoa(since), nil).list("changes") {
		got[ch.str("path")] = ch["deleted"] == true
	}
	if len(got) != 2 || !got["notes.txt"] || got["renamed.txt"] {
		t.Fatalf("changes after rename: %v", got)
	}
	if l := b.want(200, "GET", "/api/v1/files/changes", nil).list("changes"); len(l) != 0 {
		t.Fatalf("bilal sees aisha's changes: %v", l)
	}
	// A waiting device hears about a change at once.
	next := a.want(200, "GET", "/api/v1/files/changes", nil).num("next")
	done := make(chan int)
	go func() {
		start := time.Now()
		r := a.want(200, "GET", "/api/v1/files/changes?wait=20&since="+itoa(next), nil)
		if time.Since(start) > 10*time.Second {
			t.Error("long poll did not wake")
		}
		done <- len(r.list("changes"))
	}()
	time.Sleep(50 * time.Millisecond)
	a.upload("late.txt", []byte("late"))
	if n := <-done; n != 1 {
		t.Fatalf("long poll returned %d changes", n)
	}
}

func TestShareWithNamedUser(t *testing.T) {
	c := startCloud(t)
	a, b, x := c.user("aisha"), c.user("bilal"), c.user("xavier")
	f := a.upload("plan.txt", []byte("v1"))
	p := "/api/v1/files/" + f.str("id")
	a.want(404, "POST", p+"/shares", m{"username": "nobody"})
	a.want(200, "POST", p+"/shares", m{"username": "bilal"})
	if string(b.download(f.str("id"))) != "v1" {
		t.Fatal("bilal cannot read")
	}
	if l := b.want(200, "GET", "/api/v1/files?shared=true", nil).list("files"); len(l) != 1 || l[0].str("owner") != "aisha" || l[0]["shared_with"] != nil {
		t.Fatalf("shared list: %v", l)
	}
	if r, _ := b.raw("PUT", p+"/content", []byte("hack")); r.StatusCode != 403 {
		t.Fatalf("read-only share allowed a write: %d", r.StatusCode)
	}
	x.want(404, "GET", p, nil)
	a.want(200, "POST", p+"/shares", m{"username": "bilal", "permission": "write"})
	if r, _ := b.raw("PUT", p+"/content", []byte("v2")); r.StatusCode != 200 {
		t.Fatalf("write share: %d", r.StatusCode)
	}
	if string(a.download(f.str("id"))) != "v2" {
		t.Fatal("owner does not see the change")
	}
	b.want(403, "DELETE", p, nil)
	b.want(403, "POST", p+"/shares", m{"username": "xavier"})
	a.want(200, "DELETE", p+"/shares?username=bilal", nil)
	b.want(404, "GET", p, nil)
}

func TestShareLinks(t *testing.T) {
	c := startCloud(t)
	a, b := c.user("aisha"), c.user("bilal")
	f := a.upload("doc.pdf", []byte("pdf"))
	base := "/api/v1/files/" + f.str("id") + "/links"
	link := a.want(201, "POST", base, m{"expires_in": 3600})
	if r, out := c.anon().raw("GET", link.str("path"), nil); r.StatusCode != 200 || string(out) != "pdf" {
		t.Fatalf("open link: %d %s", r.StatusCode, out)
	}
	c.anon().want(404, "GET", sharePrefix+"guess", nil)
	raw, _ := os.ReadFile(c.srv.statePath("share_links"))
	if bytes.Contains(raw, []byte(link.str("token"))) {
		t.Fatal("link token is stored in clear")
	}
	b.want(404, "DELETE", base+"/"+link.str("id"), nil)
	b.want(404, "GET", base, nil)
	a.want(200, "DELETE", base+"/"+link.str("id"), nil)
	c.anon().want(404, "GET", link.str("path"), nil)

	// Expiry.
	link = a.want(201, "POST", base, m{"expires_in": 60})
	c.clock.advance(61 * time.Second)
	c.anon().want(404, "GET", link.str("path"), nil)
	a.want(400, "POST", base, m{"expires_in": -1})

	// Password with lockout.
	link = a.want(201, "POST", base, m{"password": "bismillah"})
	c.anon().want(401, "GET", link.str("path"), nil)
	if r, _ := c.anon().raw("GET", link.str("path"), nil, "X-Share-Password", "bismillah"); r.StatusCode != 200 {
		t.Fatalf("right password: %d", r.StatusCode)
	}
	for i := 0; i < 10; i++ {
		if r, _ := c.anon().raw("GET", link.str("path"), nil, "X-Share-Password", "wrong"); r.StatusCode != 401 {
			t.Fatalf("wrong password %d: %d", i, r.StatusCode)
		}
	}
	if r, _ := c.anon().raw("GET", link.str("path"), nil, "X-Share-Password", "bismillah"); r.StatusCode != 429 || r.Header.Get("Retry-After") == "" {
		t.Fatalf("guessing must lock the link: %d", r.StatusCode)
	}
	// Deleting the file ends its links.
	link = a.want(201, "POST", base, m{})
	a.want(200, "DELETE", "/api/v1/files/"+f.str("id"), nil)
	c.anon().want(404, "GET", link.str("path"), nil)
}

func TestDamagedChunkIsReported(t *testing.T) {
	c := startCloud(t)
	a := c.user("aisha")
	f := a.upload("x.bin", []byte("precious"))
	_ = filepath.WalkDir(c.srv.objectsDir(), func(p string, d fs.DirEntry, err error) error {
		if err == nil && !d.IsDir() {
			raw, _ := os.ReadFile(p)
			raw[len(raw)-1] ^= 1
			_ = os.WriteFile(p, raw, 0600)
		}
		return nil
	})
	a.want(500, "GET", "/api/v1/files/"+f.str("id")+"/content", nil)
}
