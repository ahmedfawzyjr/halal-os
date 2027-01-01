package main

import (
	"bytes"
	"encoding/base64"
	"io/fs"
	"os"
	"os/exec"
	"path/filepath"
	"sort"
	"strings"
	"testing"
	"time"

	"github.com/halalos/halal-cloud/client"
)

const passphrase = "a long family passphrase"

func device(t *testing.T, c *cloud, user, phrase string) (*client.Folder, string) {
	t.Helper()
	cl, err := client.Login(c.url, user, testPassword, "")
	if err != nil {
		t.Fatal(err)
	}
	keys, err := client.DeriveKeys(user, phrase)
	if err != nil {
		t.Fatal(err)
	}
	dir := t.TempDir()
	return &client.Folder{Client: cl, Keys: keys, Root: dir}, dir
}

func put(t *testing.T, dir, rel, content string) {
	t.Helper()
	p := filepath.Join(dir, rel)
	if err := os.MkdirAll(filepath.Dir(p), 0755); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(p, []byte(content), 0644); err != nil {
		t.Fatal(err)
	}
}

func tree(dir string) map[string]string {
	out := map[string]string{}
	_ = filepath.WalkDir(dir, func(p string, d fs.DirEntry, err error) error {
		if err == nil && d.IsDir() && d.Name() == ".halal-sync" {
			return filepath.SkipDir
		}
		if err == nil && d.Type().IsRegular() {
			raw, _ := os.ReadFile(p)
			rel, _ := filepath.Rel(dir, p)
			out[rel] = string(raw)
		}
		return nil
	})
	return out
}

func syncNow(t *testing.T, f *client.Folder) client.Result {
	t.Helper()
	r, err := f.Sync()
	if err != nil {
		t.Fatal(err)
	}
	return r
}

func TestEncryptedFolderSync(t *testing.T) {
	c := startCloud(t)
	a := c.user("aisha")
	one, dir1 := device(t, c, "aisha", passphrase)
	two, dir2 := device(t, c, "aisha", passphrase)
	big := string(noise(40, 3<<20))
	put(t, dir1, "notes/plan.txt", "buy dates")
	put(t, dir1, "big.bin", big)
	put(t, dir1, "empty", "")
	put(t, dir1, "exact", strings.Repeat("x", 64<<10)) // exactly one segment
	if r := syncNow(t, one); r.Uploaded != 4 {
		t.Fatalf("upload: %+v", r)
	}
	if r := syncNow(t, two); r.Downloaded != 4 {
		t.Fatalf("download: %+v", r)
	}
	if got := tree(dir2); len(got) != 4 || got["notes/plan.txt"] != "buy dates" || got["big.bin"] != big || got["empty"] != "" || len(got["exact"]) != 64<<10 {
		t.Fatalf("second device has %d files", len(got))
	}
	for _, f := range []*client.Folder{one, two} {
		if r := syncNow(t, f); r != (client.Result{}) {
			t.Fatalf("nothing changed, yet: %+v", r)
		}
	}

	// The server sees neither names nor contents.
	for _, f := range a.want(200, "GET", "/api/v1/files", nil).list("files") {
		raw := a.download(f.str("id"))
		if strings.Contains(f.str("path"), "plan") || bytes.Contains(raw, []byte("buy dates")) || bytes.Contains(raw, []byte("plan.txt")) {
			t.Fatalf("readable on the server: %v", f)
		}
	}

	// Edits and deletions travel both ways.
	put(t, dir2, "notes/plan.txt", "buy dates and milk")
	os.Remove(filepath.Join(dir2, "empty"))
	if r := syncNow(t, two); r.Uploaded != 1 || r.DeletedRemotely != 1 {
		t.Fatalf("second device: %+v", r)
	}
	if r := syncNow(t, one); r.Downloaded != 1 || r.DeletedLocally != 1 {
		t.Fatalf("first device: %+v", r)
	}
	if got := tree(dir1); len(got) != 3 || got["notes/plan.txt"] != "buy dates and milk" {
		t.Fatal("first device did not follow")
	}

	// Both edit the same file offline: nothing is lost.
	put(t, dir1, "notes/plan.txt", "version one")
	put(t, dir2, "notes/plan.txt", "version two")
	syncNow(t, one)
	if r := syncNow(t, two); r.Conflicts != 1 {
		t.Fatalf("conflict: %+v", r)
	}
	syncNow(t, one)
	for _, d := range []string{dir1, dir2} {
		var texts []string
		for p, s := range tree(d) {
			if strings.HasPrefix(p, "notes/") {
				texts = append(texts, s)
			}
		}
		sort.Strings(texts)
		if strings.Join(texts, "|") != "version one|version two" {
			t.Fatalf("after a conflict: %v", texts)
		}
	}
	// An edit wins over a deletion elsewhere.
	os.Remove(filepath.Join(dir1, "exact"))
	put(t, dir2, "exact", "edited")
	syncNow(t, one)
	syncNow(t, two)
	syncNow(t, one)
	if tree(dir1)["exact"] != "edited" {
		t.Fatal("an edited file was lost to a deletion")
	}
}

func TestEncryptedSyncRejectsTampering(t *testing.T) {
	c := startCloud(t)
	a := c.user("aisha")
	one, dir1 := device(t, c, "aisha", passphrase)
	put(t, dir1, "a.txt", "content a")
	put(t, dir1, "b.txt", strings.Repeat("b", 200<<10))
	syncNow(t, one)

	wrong, _ := device(t, c, "aisha", "another passphrase")
	if _, err := wrong.Sync(); err == nil || len(tree(wrong.Root)) != 0 {
		t.Fatalf("wrong passphrase: %v", err)
	}
	files := a.want(200, "GET", "/api/v1/files", nil).list("files")
	orig := map[string][]byte{}
	for _, f := range files {
		orig[f.str("path")] = a.download(f.str("id"))
	}
	p0, p1 := files[0].str("path"), files[1].str("path")
	flipped := append([]byte{}, orig[p0]...)
	flipped[len(flipped)-1] ^= 1
	long := p0
	if len(orig[p1]) > len(orig[p0]) {
		long = p1
	}
	for name, evil := range map[string]map[string][]byte{
		"flipped bit": {p0: flipped},
		"swapped":     {p0: orig[p1], p1: orig[p0]},
		"truncated":   {long: orig[long][:40+2*(64<<10+16)]}, // cut at a segment border
	} {
		for p, raw := range evil {
			a.upload(p, raw)
		}
		victim, dir := device(t, c, "aisha", passphrase)
		if _, err := victim.Sync(); err == nil {
			t.Errorf("%s content was accepted", name)
		}
		for rel, s := range tree(dir) {
			if s != tree(dir1)[rel] {
				t.Errorf("%s: wrong content written to %s", name, rel)
			}
		}
		for p, raw := range orig {
			a.upload(p, raw)
		}
	}
}

func TestFolderWatch(t *testing.T) {
	c := startCloud(t)
	c.user("aisha")
	one, dir1 := device(t, c, "aisha", passphrase)
	two, dir2 := device(t, c, "aisha", passphrase)
	stop, done := make(chan struct{}), make(chan error, 1)
	go func() { done <- two.Watch(stop, 10*time.Second) }()
	time.Sleep(200 * time.Millisecond)
	put(t, dir1, "live.txt", "now")
	syncNow(t, one)
	for end := time.Now().Add(5 * time.Second); tree(dir2)["live.txt"] != "now"; time.Sleep(10 * time.Millisecond) {
		if time.Now().After(end) {
			t.Fatal("the change did not arrive")
		}
	}
	close(stop)
	if err := <-done; err != nil {
		t.Fatal(err)
	}
}

func TestEncryptedMessagingClient(t *testing.T) {
	c := startCloud(t)
	c.user("aisha")
	b := c.user("bilal")
	open := func(user string) (*client.Client, *client.Identity) {
		cl, err := client.Login(c.url, user, testPassword, "")
		if err != nil {
			t.Fatal(err)
		}
		id, err := client.OpenIdentity(filepath.Join(t.TempDir(), "id.json"))
		if err != nil {
			t.Fatal(err)
		}
		return cl, id
	}
	ac, aid := open("aisha")
	bc, bid := open("bilal")
	if err := ac.Send(aid, "bilal", "too early"); err == nil {
		t.Fatal("sent without keys")
	}
	if err := bc.Publish(bid); err != nil {
		t.Fatal(err)
	}
	const text = "السلام عليكم، اللقاء بعد المغرب"
	if err := ac.Send(aid, "bilal", text); err != nil {
		t.Fatal(err)
	}
	stored := b.want(200, "GET", "/api/v1/messages/inbox", nil).list("messages")[0]
	raw, _ := base64.StdEncoding.DecodeString(stored.str("ciphertext"))
	if bytes.Contains(raw, []byte("المغرب")) {
		t.Fatal("the server can read the message")
	}
	in, err := bc.Receive(bid, 0)
	if err != nil || len(in) != 1 || in[0].Err != nil || in[0].Text != text || in[0].From != "aisha" {
		t.Fatalf("receive: %+v %v", in, err)
	}
	if aid.PeerFingerprint("bilal") != bid.Fingerprint() || bid.PeerFingerprint("aisha") != aid.Fingerprint() {
		t.Fatal("fingerprints do not match")
	}
	// The one-time key is gone, so the stored ciphertext no longer opens.
	if in, _ = bc.Receive(bid, 0); len(in) != 1 || in[0].Err == nil {
		t.Fatalf("opened twice: %+v", in)
	}
	// Alterations, and a message replayed under another name, are refused.
	if err := ac.Send(aid, "bilal", "second"); err != nil {
		t.Fatal(err)
	}
	c.srv.mu.Lock()
	m := &c.srv.messages[1]
	genuine := m.Ciphertext
	m.From = "mallory"
	c.srv.mu.Unlock()
	if in, _ = bc.Receive(bid, 1); in[0].Err == nil {
		t.Fatal("forged sender accepted")
	}
	c.srv.mu.Lock()
	c.srv.messages[1].From = "aisha"
	c.srv.messages[1].Ciphertext = genuine
	c.srv.mu.Unlock()
	if in, _ = bc.Receive(bid, 1); in[0].Err != nil || in[0].Text != "second" {
		t.Fatalf("genuine message after a forgery: %+v", in)
	}
	// A server that swaps the key is caught once the key is pinned.
	_, evil := open("bilal")
	if err := bc.Publish(evil); err != nil {
		t.Fatal(err)
	}
	if err := ac.Send(aid, "bilal", "secret"); err == nil || !strings.Contains(err.Error(), "changed") {
		t.Fatalf("swapped key: %v", err)
	}
}

// TestSyncCommand runs the built program the way a user does.
func TestSyncCommand(t *testing.T) {
	c := startCloud(t)
	c.user("aisha")
	bin := filepath.Join(t.TempDir(), "halal-sync")
	if out, err := exec.Command("go", "build", "-o", bin, "./cmd/halal-sync").CombinedOutput(); err != nil {
		t.Fatalf("build: %v\n%s", err, out)
	}
	run := func(args ...string) (string, error) {
		cmd := exec.Command(bin, append([]string{"-server", c.url, "-user", "aisha", "-identity", filepath.Join(t.TempDir(), "id")}, args...)...)
		cmd.Env = append(os.Environ(), "HALAL_PASSWORD="+testPassword, "HALAL_SYNC_PASSPHRASE="+passphrase)
		out, err := cmd.CombinedOutput()
		return string(out), err
	}
	dir1, dir2 := t.TempDir(), t.TempDir()
	put(t, dir1, "a/b.txt", "hello")
	if out, err := run("sync", dir1); err != nil || !strings.Contains(out, "uploaded 1") {
		t.Fatalf("%v\n%s", err, out)
	}
	if out, err := run("sync", dir2); err != nil || tree(dir2)["a/b.txt"] != "hello" {
		t.Fatalf("%v\n%s", err, out)
	}
	if out, err := run("sync", filepath.Join(dir1, "missing")); err == nil {
		t.Fatalf("a missing folder must be an error:\n%s", out)
	}
	if out, err := run("publish-keys"); err != nil || !strings.Contains(out, "fingerprint") {
		t.Fatalf("%v\n%s", err, out)
	}
}
