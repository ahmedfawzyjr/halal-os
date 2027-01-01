package main

import (
	"bytes"
	"context"
	"crypto/hmac"
	"crypto/sha256"
	"encoding/hex"
	"fmt"
	"io"
	"net/http"
	"net/http/httptest"
	"net/url"
	"os"
	"path/filepath"
	"sort"
	"strings"
	"sync"
	"testing"
	"time"
)

func TestIncrementalBackupAndRestoreAnyPoint(t *testing.T) {
	c := startCloud(t)
	a, b := c.user("aisha"), c.user("bilal")
	big, small := noise(10, 3*chunkSize), []byte("v1")
	a.upload("big.bin", big)
	a.upload("note.txt", small)
	a.want(200, "POST", "/api/v1/sync/push", m{"data_type": "notes", "payload": "n1"})
	b.want(200, "POST", "/api/v1/sync/push", m{"data_type": "notes", "payload": "bilal's"})
	doc := a.want(201, "POST", "/api/v1/documents", m{"title": "d", "content": "old"})
	a.want(200, "POST", "/api/v1/bookmarks/sync", m{"changes": []m{{"id": "1", "url": "https://a.example"}}})
	a.want(200, "PATCH", "/api/v1/profile", m{"display_name": "Aisha"})

	one := a.want(201, "POST", "/api/v1/backups", nil)
	if one.str("kind") != "full" || one.obj("stats").num("files_changed") != 2 {
		t.Fatalf("first backup: %v", one)
	}
	// Change one small file and one chunk of the big one.
	big2 := append([]byte{}, big...)
	big2[chunkSize+5] ^= 1
	a.upload("big.bin", big2)
	a.upload("new.txt", []byte("new"))
	c.clock.advance(time.Second)
	two := a.want(201, "POST", "/api/v1/backups", nil)
	st := two.obj("stats")
	if two.str("kind") != "incremental" || two.str("parent") != one.str("id") || st.num("files_total") != 3 || st.num("files_changed") != 2 || st.num("bytes_new") != chunkSize+3 {
		t.Fatalf("second backup should store one chunk and one small file only: %v", two)
	}

	// Wreck everything.
	for _, f := range a.want(200, "GET", "/api/v1/files", nil).list("files") {
		a.want(200, "DELETE", "/api/v1/files/"+f.str("id"), nil)
	}
	a.upload("extra.txt", []byte("extra"))
	a.want(200, "PUT", "/api/v1/documents/"+doc.str("id"), m{"base_revision": 1, "content": "ruined"})
	a.want(200, "POST", "/api/v1/sync/push", m{"data_type": "notes", "payload": "n2"})
	a.want(200, "POST", "/api/v1/bookmarks/sync", m{"changes": []m{{"id": "1", "base_version": 1, "deleted": true}, {"id": "2", "url": "https://b.example"}}})
	a.want(200, "PATCH", "/api/v1/profile", m{"display_name": "?"})

	// Another account can neither see nor use the backup.
	p := "/api/v1/backups/" + one.str("id")
	b.want(404, "GET", p, nil)
	b.want(404, "POST", p+"/restore", nil)
	b.want(404, "DELETE", p, nil)
	if l := b.want(200, "GET", "/api/v1/backups", nil).list("backups"); len(l) != 0 {
		t.Fatalf("bilal sees %v", l)
	}

	// One single file first.
	a.want(404, "POST", p+"/restore", m{"paths": []string{"nope"}})
	a.want(200, "POST", p+"/restore", m{"paths": []string{"note.txt"}})
	files := func() map[string]string {
		out := map[string]string{}
		for _, f := range a.want(200, "GET", "/api/v1/files", nil).list("files") {
			out[f.str("path")] = string(a.download(f.str("id")))
		}
		return out
	}
	if got := files(); len(got) != 2 || got["note.txt"] != "v1" || got["extra.txt"] != "extra" {
		t.Fatalf("single file restore touched other things: %d files", len(got))
	}
	// Then everything, as of the first point.
	a.want(200, "POST", p+"/restore", m{"delete_extra": true})
	if got := files(); len(got) != 2 || got["big.bin"] != string(big) || got["note.txt"] != "v1" {
		t.Fatal("full restore of the first point is wrong")
	}
	if d := a.want(200, "GET", "/api/v1/documents/"+doc.str("id"), nil); d.str("content") != "old" || d.num("revision") != 3 {
		t.Fatalf("document: %v", d)
	}
	if bl := a.want(200, "GET", "/api/v1/sync/pull", nil).list("blocks"); len(bl) != 1 || bl[0].str("payload") != "n1" {
		t.Fatalf("sync blocks: %v", bl)
	}
	if bm := a.want(200, "GET", "/api/v1/bookmarks", nil).list("bookmarks"); len(bm) != 1 || bm[0].str("url") != "https://a.example" {
		t.Fatalf("bookmarks: %v", bm)
	}
	if n := a.want(200, "GET", "/api/v1/profile", nil).obj("profile").str("display_name"); n != "Aisha" {
		t.Fatalf("profile: %q", n)
	}
	if bl := b.want(200, "GET", "/api/v1/sync/pull", nil).list("blocks"); len(bl) != 1 {
		t.Fatal("restoring aisha's backup changed bilal's data")
	}
	// The second point is still complete, also after the first is gone.
	a.want(200, "DELETE", p, nil)
	a.want(200, "POST", "/api/v1/backups/"+two.str("id")+"/restore", m{"sections": []string{"files"}, "delete_extra": true})
	if got := files(); len(got) != 3 || got["big.bin"] != string(big2) || got["new.txt"] != "new" {
		t.Fatal("restore of the second point is wrong")
	}
}

func TestScheduledBackupAndRetention(t *testing.T) {
	c := startCloud(t)
	a := c.user("aisha")
	a.want(400, "PUT", "/api/v1/backups/schedule", m{"enabled": true, "interval_minutes": 1})
	a.want(503, "PUT", "/api/v1/backups/schedule", m{"enabled": true, "target": "s3"})
	a.want(200, "PUT", "/api/v1/backups/schedule", m{"enabled": true, "interval_minutes": 60, "keep": 2})
	manual := a.want(201, "POST", "/api/v1/backups", nil).str("id")
	c.srv.StartBackground(5 * time.Millisecond)

	ids := func() (auto []string, hasManual bool) {
		for _, x := range a.want(200, "GET", "/api/v1/backups", nil).list("backups") {
			if x["automatic"] == true {
				auto = append(auto, x.str("id"))
			} else if x.str("id") == manual {
				hasManual = true
			}
		}
		return
	}
	time.Sleep(40 * time.Millisecond)
	if auto, _ := ids(); len(auto) != 0 {
		t.Fatal("a backup ran before it was due")
	}
	last := ""
	for i := 0; i < 4; i++ {
		a.upload("f.txt", []byte{byte(i)})
		c.clock.advance(61 * time.Minute)
		deadline := time.Now().Add(5 * time.Second)
		for {
			auto, _ := ids()
			if len(auto) > 0 && auto[len(auto)-1] != last {
				last = auto[len(auto)-1]
				break
			}
			if time.Now().After(deadline) {
				t.Fatalf("backup %d did not run", i)
			}
			time.Sleep(5 * time.Millisecond)
		}
	}
	time.Sleep(30 * time.Millisecond)
	auto, hasManual := ids()
	if len(auto) != 2 || !hasManual {
		t.Fatalf("retention: %d automatic, manual kept=%v", len(auto), hasManual)
	}
	sch := a.want(200, "GET", "/api/v1/backups/schedule", nil)
	if sch.str("last_error") != "" || sch.str("last_run") == "" {
		t.Fatalf("schedule state: %v", sch)
	}

	// Clean shutdown: Close returns, and nothing runs afterwards.
	done := make(chan struct{})
	go func() { c.srv.Close(); close(done) }()
	select {
	case <-done:
	case <-time.After(5 * time.Second):
		t.Fatal("Close hangs")
	}
	c.clock.advance(3 * time.Hour)
	time.Sleep(30 * time.Millisecond)
	if after, _ := ids(); after[len(after)-1] != last {
		t.Fatal("a backup ran after Close")
	}
}

func TestScheduledBackupFailureIsVisible(t *testing.T) {
	c := startCloud(t)
	a := c.user("aisha")
	c.srv.targets[targetLocal] = brokenTarget{}
	a.want(200, "PUT", "/api/v1/backups/schedule", m{"enabled": true, "interval_minutes": 60, "target": "local"})
	c.clock.advance(2 * time.Hour)
	c.srv.runDueBackups()
	if s := a.want(200, "GET", "/api/v1/backups/schedule", nil); s.str("last_error") == "" {
		t.Fatalf("failure hidden: %v", s)
	}
	a.want(502, "POST", "/api/v1/backups", m{"target": "local"})
	if l := a.want(200, "GET", "/api/v1/backups", nil).list("backups"); len(l) != 0 {
		t.Fatalf("a failed backup is listed: %v", l)
	}
	// Deletion must not claim success while copies are out of reach.
	a.want(502, "POST", "/api/v1/privacy/delete-account", m{"password": testPassword, "confirm": "aisha"})
	a.want(200, "GET", "/api/v1/profile", nil)
}

type brokenTarget struct{}

var errBroken = fmt.Errorf("disk unplugged")

func (brokenTarget) Put(context.Context, string, []byte) error      { return errBroken }
func (brokenTarget) Get(context.Context, string) ([]byte, error)    { return nil, errBroken }
func (brokenTarget) Delete(context.Context, string) error           { return errBroken }
func (brokenTarget) List(context.Context, string) ([]string, error) { return nil, errBroken }

// exerciseTarget runs the full life of backups on an external target, including losing the server.
func exerciseTarget(t *testing.T, c *cloud, name string, objects func() int) {
	a := c.user("aisha")
	content := noise(11, 2*chunkSize+77)
	a.upload("qasida.mp3", content)
	a.want(200, "POST", "/api/v1/sync/push", m{"data_type": "notes", "payload": "remember"})
	used := a.want(200, "GET", "/api/v1/storage/usage", nil).num("used_bytes")
	one := a.want(201, "POST", "/api/v1/backups", m{"target": name})
	if got := a.want(200, "GET", "/api/v1/storage/usage", nil).num("used_bytes"); got != used {
		t.Fatalf("an external backup changed local usage from %d to %d", used, got)
	}
	a.upload("small.txt", []byte("small"))
	c.clock.advance(time.Second)
	two := a.want(201, "POST", "/api/v1/backups", m{"target": name})
	if st := two.obj("stats"); st.num("chunks_new") != 1 || st.num("bytes_new") != 5 {
		t.Fatalf("second backup is not incremental: %v", two)
	}
	key := a.want(200, "POST", "/api/v1/backups/restore-key", m{"password": testPassword}).str("restore_key")
	a.want(401, "POST", "/api/v1/backups/restore-key", m{"password": "wrong"})

	// The server burns down. A new one with the same secret and target brings everything back.
	fresh := startCloud(t)
	fresh.srv.targets = c.srv.targets
	n := fresh.user("aisha-again")
	n.want(403, "POST", "/api/v1/backups/import", m{"target": name, "restore_key": key[:len(key)-1] + "x"})
	n.want(403, "POST", "/api/v1/backups/import", m{"target": name, "restore_key": ""})
	if r := n.want(200, "POST", "/api/v1/backups/import", m{"target": name, "restore_key": key}); r.num("added") != 2 {
		t.Fatalf("import: %v", r)
	}
	n.want(200, "POST", "/api/v1/backups/"+two.str("id")+"/restore", nil)
	files := n.want(200, "GET", "/api/v1/files", nil).list("files")
	if len(files) != 2 || !bytes.Equal(n.download(files[0].str("id")), content) {
		t.Fatalf("restored files: %v", files)
	}
	if bl := n.want(200, "GET", "/api/v1/sync/pull", nil).list("blocks"); len(bl) != 1 || bl[0].str("payload") != "remember" {
		t.Fatalf("restored blocks: %v", bl)
	}

	// Deleting a backup keeps what the other needs; deleting the account leaves nothing.
	before := objects()
	a.want(200, "DELETE", "/api/v1/backups/"+one.str("id"), nil)
	if objects() != before-1 {
		t.Fatalf("objects: %d then %d", before, objects())
	}
	a.want(200, "POST", "/api/v1/backups/"+two.str("id")+"/restore", m{"sections": []string{"files"}})
	a.want(200, "POST", "/api/v1/privacy/delete-account", m{"password": testPassword, "confirm": "aisha"})
	if objects() != 0 {
		t.Fatalf("%d objects outlive the account", objects())
	}
}

func TestLocalDirectoryBackup(t *testing.T) {
	dir := filepath.Join(t.TempDir(), "usb-disk")
	t.Setenv("HALAL_BACKUP_DIR", dir)
	c := startCloud(t)
	exerciseTarget(t, c, targetLocal, func() int {
		n := 0
		_ = filepath.WalkDir(dir, func(p string, d os.DirEntry, err error) error {
			if err == nil && !d.IsDir() {
				n++
				if raw, _ := os.ReadFile(p); bytes.Contains(raw, []byte("remember")) {
					t.Error("the backup is readable")
				}
			}
			return nil
		})
		return n
	})
	if err := (dirTarget{root: dir}).Put(context.Background(), "../../escape", nil); err == nil {
		t.Fatal("backup keys must not traverse")
	}
}

// fakeS3 is a tiny S3 server that checks signatures with its own implementation of SigV4.
type fakeS3 struct {
	mu      sync.Mutex
	objects map[string][]byte
	rejects int
	secret  string
}

func mac(key []byte, s string) []byte {
	h := hmac.New(sha256.New, key)
	io.WriteString(h, s)
	return h.Sum(nil)
}

func (f *fakeS3) signatureOK(r *http.Request, body []byte) bool {
	auth := strings.TrimPrefix(r.Header.Get("Authorization"), "AWS4-HMAC-SHA256 ")
	part := map[string]string{}
	for _, kv := range strings.Split(auth, ",") {
		k, v, _ := strings.Cut(strings.TrimSpace(kv), "=")
		part[k] = v
	}
	scope := strings.SplitN(part["Credential"], "/", 2)
	sum := sha256.Sum256(body)
	if len(scope) != 2 || scope[0] != "AKTEST" || r.Header.Get("X-Amz-Content-Sha256") != hex.EncodeToString(sum[:]) {
		return false
	}
	lines := ""
	for _, h := range strings.Split(part["SignedHeaders"], ";") {
		v := r.Header.Get(h)
		if h == "host" {
			v = r.Host
		}
		lines += h + ":" + v + "\n"
	}
	qs := strings.Split(r.URL.RawQuery, "&")
	sort.Strings(qs)
	canon := r.Method + "\n" + r.URL.EscapedPath() + "\n" + strings.Join(qs, "&") + "\n" + lines + "\n" + part["SignedHeaders"] + "\n" + hex.EncodeToString(sum[:])
	cs := sha256.Sum256([]byte(canon))
	date := r.Header.Get("X-Amz-Date")
	k := mac(mac(mac(mac([]byte("AWS4"+f.secret), date[:8]), "eu-test-1"), "s3"), "aws4_request")
	want := hex.EncodeToString(mac(k, "AWS4-HMAC-SHA256\n"+date+"\n"+scope[1]+"\n"+hex.EncodeToString(cs[:])))
	return want == part["Signature"]
}

func (f *fakeS3) ServeHTTP(w http.ResponseWriter, r *http.Request) {
	body, _ := io.ReadAll(r.Body)
	f.mu.Lock()
	defer f.mu.Unlock()
	if !f.signatureOK(r, body) {
		f.rejects++
		w.WriteHeader(403)
		io.WriteString(w, "<Error><Code>SignatureDoesNotMatch</Code></Error>")
		return
	}
	key := strings.TrimPrefix(strings.TrimPrefix(r.URL.Path, "/bucket"), "/")
	switch {
	case r.Method == "PUT":
		f.objects[key] = body
	case r.Method == "DELETE":
		delete(f.objects, key)
		w.WriteHeader(204)
	case key == "": // ListObjectsV2, two keys a page to exercise pagination
		q := r.URL.Query()
		var keys []string
		for k := range f.objects {
			if strings.HasPrefix(k, q.Get("prefix")) && k > q.Get("continuation-token") {
				keys = append(keys, k)
			}
		}
		sort.Strings(keys)
		more := len(keys) > 2
		if more {
			keys = keys[:2]
		}
		fmt.Fprintf(w, "<ListBucketResult><IsTruncated>%v</IsTruncated>", more)
		for _, k := range keys {
			fmt.Fprintf(w, "<Contents><Key>%s</Key></Contents>", k)
		}
		if more {
			fmt.Fprintf(w, "<NextContinuationToken>%s</NextContinuationToken>", keys[1])
		}
		io.WriteString(w, "</ListBucketResult>")
	default:
		if o, ok := f.objects[key]; ok {
			w.Write(o)
		} else {
			w.WriteHeader(404)
			io.WriteString(w, "<Error><Code>NoSuchKey</Code></Error>")
		}
	}
}

func TestS3Backup(t *testing.T) {
	fake := &fakeS3{objects: map[string][]byte{}, secret: "s3cr3t/key"}
	ts := httptest.NewServer(fake)
	defer ts.Close()
	t.Setenv("HALAL_S3_ENDPOINT", ts.URL)
	t.Setenv("HALAL_S3_REGION", "eu-test-1")
	t.Setenv("HALAL_S3_BUCKET", "bucket")
	t.Setenv("HALAL_S3_ACCESS_KEY", "AKTEST")
	t.Setenv("HALAL_S3_SECRET_KEY", "s3cr3t/key")
	c := startCloud(t)
	exerciseTarget(t, c, targetS3, func() int {
		fake.mu.Lock()
		defer fake.mu.Unlock()
		for _, o := range fake.objects {
			if bytes.Contains(o, []byte("remember")) {
				t.Error("the backup is readable")
			}
		}
		return len(fake.objects)
	})
	if fake.rejects != 0 {
		t.Fatalf("%d requests had a bad signature", fake.rejects)
	}
	// An object lost on the target is reported, and uploaded again by the next backup.
	b := c.user("bilal")
	b.upload("x.txt", []byte("xyz"))
	bak := b.want(201, "POST", "/api/v1/backups", m{"target": "s3"})
	fake.mu.Lock()
	for k := range fake.objects {
		if strings.Contains(k, "/chunks/") {
			delete(fake.objects, k)
		}
	}
	fake.mu.Unlock()
	b.want(422, "POST", "/api/v1/backups/"+bak.str("id")+"/restore", nil)
	c.clock.advance(time.Second)
	bak = b.want(201, "POST", "/api/v1/backups", m{"target": "s3"})
	b.want(200, "POST", "/api/v1/backups/"+bak.str("id")+"/restore", nil)

	t.Setenv("HALAL_S3_SECRET_KEY", "wrong")
	targets, err := targetsFromEnv()
	if err != nil {
		t.Fatal(err)
	}
	if err := targets[targetS3].Put(context.Background(), "k", []byte("v")); err == nil || strings.Contains(err.Error(), "wrong") {
		t.Fatalf("bad credentials: %v", err)
	}
}

// The expected signatures are the worked examples in Amazon's "Signature Calculations for the Authorization Header".
func TestSigV4AgainstAWSExamples(t *testing.T) {
	at := time.Date(2013, 5, 24, 0, 0, 0, 0, time.UTC)
	empty := hashToken("")
	for _, x := range []struct{ url, rng, want string }{
		{"https://examplebucket.s3.amazonaws.com/test.txt", "bytes=0-9", "f0e8bdb87c964420e857bd35b5d6ed310bd44f0170aba48dd91039c6036bdb41"},
		{"https://examplebucket.s3.amazonaws.com/?max-keys=2&prefix=J", "", "34b48302e7b5fa45bde8084f4b7868a86f0a534bc59db6670ed5711ef69dc6f7"},
	} {
		u, _ := url.Parse(x.url)
		req := &http.Request{Method: "GET", URL: u, Header: http.Header{}}
		if x.rng != "" {
			req.Header.Set("Range", x.rng)
		}
		signV4(req, empty, "AKIAIOSFODNN7EXAMPLE", "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY", "us-east-1", "s3", at)
		if got := req.Header.Get("Authorization"); !strings.HasSuffix(got, "Signature="+x.want) {
			t.Errorf("%s:\n got %s\nwant %s", x.url, got, x.want)
		}
	}
}

func TestLedgerBackupStaysInsideTheAccount(t *testing.T) {
	c := startCloud(t)
	a, b := c.user("aisha"), c.user("bilal")
	a.want(200, "POST", "/api/v1/sync/push", m{"data_type": "notes", "payload": "a1"})
	id := a.want(200, "POST", "/api/v1/storage/backup", nil).str("backup_id")
	b.want(200, "POST", "/api/v1/sync/push", m{"data_type": "notes", "payload": "b1"})
	b.want(404, "POST", "/api/v1/storage/restore", m{"backup_id": id})
	a.want(200, "POST", "/api/v1/storage/restore", m{"backup_id": id})
	if l := b.want(200, "GET", "/api/v1/sync/pull", nil).list("blocks"); len(l) != 1 || l[0].str("payload") != "b1" {
		t.Fatalf("aisha's restore rolled back bilal: %v", l)
	}
	// A backup written by the previous version holds everyone's blocks; each user gets only their own.
	c.srv.mu.RLock()
	old, err := c.srv.sealLedgerBackup(c.srv.Blocks)
	c.srv.mu.RUnlock()
	if err != nil {
		t.Fatal(err)
	}
	p := filepath.Join(c.dir, "backups", "bak-123.e2ee.gz")
	if err := os.WriteFile(p, old, 0600); err != nil {
		t.Fatal(err)
	}
	if r := b.want(200, "POST", "/api/v1/storage/restore", m{"backup_id": "bak-123"}); r.num("total_blocks") != 1 {
		t.Fatalf("old backup: %v", r)
	}
	// And deleting an account takes its blocks out of it.
	a.want(200, "POST", "/api/v1/privacy/delete-account", m{"password": testPassword, "confirm": "aisha"})
	raw, _ := os.ReadFile(p)
	blocks, err := c.srv.openLedgerBackup(raw)
	if err != nil || len(blocks) != 1 || blocks[0].Owner != "bilal" {
		t.Fatalf("old backup after deletion: %v %v", blocks, err)
	}
}
