package client

import (
	"bufio"
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"io/fs"
	"net/http"
	"os"
	"path/filepath"
	"sort"
	"strings"
	"time"
)

const stateDir = ".halal-sync"

// entry is what a folder knew about a file after the last successful sync.
type entry struct {
	Local  string `json:"local"`  // SHA-256 of the readable content
	Remote string `json:"remote"` // SHA-256 of the encrypted content, used as the version
	FileID string `json:"file_id"`
}

type state struct {
	Since int64            `json:"since"`
	Files map[string]entry `json:"files"` // by slash-separated relative path
}

// Folder keeps a directory in step with the cloud. File names and contents are encrypted before upload.
type Folder struct {
	Client *Client
	Keys   Keys
	Root   string
	Log    func(format string, args ...interface{})
}

// Result counts what one sync did.
type Result struct{ Uploaded, Downloaded, DeletedLocally, DeletedRemotely, Conflicts int }

func (f *Folder) logf(format string, args ...interface{}) {
	if f.Log != nil {
		f.Log(format, args...)
	}
}

func (f *Folder) statePath() string { return filepath.Join(f.Root, stateDir, "state.json") }

func (f *Folder) load() (state, error) {
	st := state{Files: map[string]entry{}}
	raw, err := os.ReadFile(f.statePath())
	if errors.Is(err, os.ErrNotExist) {
		return st, nil
	}
	if err == nil {
		err = json.Unmarshal(raw, &st)
	}
	if st.Files == nil {
		st.Files = map[string]entry{}
	}
	return st, err
}

func (f *Folder) save(st state) error {
	raw, err := json.MarshalIndent(st, "", " ")
	if err != nil {
		return err
	}
	tmp, err := f.temp()
	if err != nil {
		return err
	}
	_, err = tmp.Write(raw)
	if cerr := tmp.Close(); err == nil {
		err = cerr
	}
	if err == nil {
		err = os.Rename(tmp.Name(), f.statePath())
	}
	if err != nil {
		os.Remove(tmp.Name())
	}
	return err
}

func (f *Folder) temp() (*os.File, error) {
	dir := filepath.Join(f.Root, stateDir)
	if err := os.MkdirAll(dir, 0700); err != nil {
		return nil, err
	}
	return os.CreateTemp(dir, "tmp-*")
}

// scan hashes every regular file. Symbolic links are left alone: following them could upload things outside the folder.
func (f *Folder) scan() (map[string]string, error) {
	out := map[string]string{}
	err := filepath.WalkDir(f.Root, func(p string, d fs.DirEntry, err error) error {
		if err != nil {
			return err
		}
		if d.IsDir() {
			if d.Name() == stateDir && filepath.Dir(p) == filepath.Clean(f.Root) {
				return filepath.SkipDir
			}
			return nil
		}
		if !d.Type().IsRegular() {
			return nil
		}
		rel, err := filepath.Rel(f.Root, p)
		if err != nil {
			return err
		}
		sum, err := hashFile(p)
		if errors.Is(err, os.ErrNotExist) {
			return nil
		}
		out[filepath.ToSlash(rel)] = sum
		return err
	})
	return out, err
}

func hashFile(p string) (string, error) {
	in, err := os.Open(p)
	if err != nil {
		return "", err
	}
	defer in.Close()
	h := sha256.New()
	if _, err := io.Copy(h, in); err != nil {
		return "", err
	}
	return hex.EncodeToString(h.Sum(nil)), nil
}

// localPath refuses names that would leave the folder, directly or through a symbolic link.
func (f *Folder) localPath(rel string) (string, error) {
	p := filepath.FromSlash(rel)
	if !filepath.IsLocal(p) || strings.ContainsAny(rel, "\x00\n") || strings.HasPrefix(rel, stateDir+"/") || rel == stateDir {
		return "", fmt.Errorf("refusing unsafe file name %q", rel)
	}
	full := f.Root
	for _, part := range strings.Split(filepath.Dir(p), string(filepath.Separator)) {
		full = filepath.Join(full, part)
		if info, err := os.Lstat(full); err == nil && info.Mode()&os.ModeSymlink != 0 {
			return "", fmt.Errorf("refusing to write %q through a symbolic link", rel)
		}
	}
	return filepath.Join(f.Root, p), nil
}

// Sync brings folder and cloud together once: remote changes first, then local ones.
// A file changed on both sides is never overwritten: the local version is kept as a conflict copy.
func (f *Folder) Sync() (Result, error) {
	var total Result
	for round := 0; round < 5; round++ { // another device may write while we do
		r, again, err := f.syncOnce()
		total.Uploaded += r.Uploaded
		total.Downloaded += r.Downloaded
		total.DeletedLocally += r.DeletedLocally
		total.DeletedRemotely += r.DeletedRemotely
		total.Conflicts += r.Conflicts
		if err != nil || !again {
			return total, err
		}
	}
	return total, errors.New("another device keeps changing the same files, try again")
}

func (f *Folder) syncOnce() (res Result, again bool, err error) {
	st, err := f.load()
	if err != nil {
		return res, false, err
	}
	changes, next, err := f.Client.changes(st.Since, 0)
	if err != nil {
		return res, false, err
	}
	local, err := f.scan()
	if err != nil {
		return res, false, err
	}
	known := map[string]string{} // remote name -> path
	for rel := range st.Files {
		known[f.Keys.remoteName(rel)] = rel
	}
	for rel := range local {
		known[f.Keys.remoteName(rel)] = rel
	}
	for _, ch := range changes {
		if !strings.HasPrefix(ch.Path, "e2e/") {
			continue
		}
		rel := known[ch.Path]
		if ch.Deleted {
			if rel != "" {
				if err := f.applyDelete(&st, local, rel, &res); err != nil {
					return res, false, err
				}
			}
			continue
		}
		if rel != "" && st.Files[rel].Remote == ch.SHA256 {
			continue // our own upload coming back
		}
		if err := f.applyRemote(&st, local, ch, &res); err != nil {
			if hasStatus(err, http.StatusNotFound) { // deleted meanwhile; the next round sees that
				again = true
				continue
			}
			return res, false, err
		}
	}
	st.Since = next
	if err := f.save(st); err != nil {
		return res, false, err
	}

	paths := make([]string, 0, len(local))
	for rel := range local {
		paths = append(paths, rel)
	}
	sort.Strings(paths)
	for _, rel := range paths {
		old, had := st.Files[rel]
		if had && old.Local == local[rel] {
			continue
		}
		e, err := f.push(rel, old.Remote)
		if hasStatus(err, http.StatusPreconditionFailed) {
			again = true
			continue
		}
		if err != nil {
			return res, false, fmt.Errorf("upload %s: %w", rel, err)
		}
		f.logf("uploaded %s", rel)
		st.Files[rel] = e
		res.Uploaded++
		if err := f.save(st); err != nil {
			return res, false, err
		}
	}
	for rel, e := range st.Files {
		if _, ok := local[rel]; ok {
			continue
		}
		resp, err := f.Client.send(http.MethodDelete, "/api/v1/files/"+e.FileID, nil, "If-Match", `"`+e.Remote+`"`)
		if hasStatus(err, http.StatusPreconditionFailed) { // changed elsewhere: that version comes back next round
			delete(st.Files, rel)
			again = true
			continue
		}
		if err != nil && !hasStatus(err, http.StatusNotFound) {
			return res, false, fmt.Errorf("delete %s: %w", rel, err)
		}
		if resp != nil {
			resp.Body.Close()
		}
		f.logf("deleted %s from the cloud", rel)
		delete(st.Files, rel)
		res.DeletedRemotely++
	}
	return res, again, f.save(st)
}

func (f *Folder) applyDelete(st *state, local map[string]string, rel string, res *Result) error {
	old, had := st.Files[rel]
	delete(st.Files, rel)
	if sum, here := local[rel]; !had || !here || sum != old.Local {
		return nil // never synced here, already gone, or edited since: an edited file is uploaded again
	}
	p, err := f.localPath(rel)
	if err != nil {
		return err
	}
	if err := os.Remove(p); err != nil && !errors.Is(err, os.ErrNotExist) {
		return err
	}
	delete(local, rel)
	res.DeletedLocally++
	f.logf("deleted %s", rel)
	return nil
}

// applyRemote downloads one file into a temporary place, verifies it, and then moves it into the folder.
func (f *Folder) applyRemote(st *state, local map[string]string, ch remoteChange, res *Result) error {
	resp, err := f.Client.send(http.MethodGet, "/api/v1/files/"+ch.FileID+"/content", nil)
	if err != nil {
		return err
	}
	defer resp.Body.Close()
	tmp, err := f.temp()
	if err != nil {
		return err
	}
	defer os.Remove(tmp.Name())
	defer tmp.Close()
	cipherSum := sha256.New()
	pr, pw := io.Pipe()
	go func() {
		pw.CloseWithError(f.Keys.decrypt(pw, io.TeeReader(resp.Body, cipherSum), ch.Path))
	}()
	defer pr.Close()
	in := bufio.NewReader(pr)
	rel, err := in.ReadString('\n') // the encrypted content starts with the path
	if err != nil {
		return fmt.Errorf("download: %w", err)
	}
	rel = strings.TrimSuffix(rel, "\n")
	if f.Keys.remoteName(rel) != ch.Path {
		return errors.New("the server returned a file under the wrong name")
	}
	p, err := f.localPath(rel)
	if err != nil {
		return err
	}
	plainSum := sha256.New()
	if _, err := io.Copy(io.MultiWriter(tmp, plainSum), in); err != nil {
		return fmt.Errorf("download %s: %w", rel, err)
	}
	if err := tmp.Close(); err != nil {
		return err
	}
	sum := hex.EncodeToString(plainSum.Sum(nil))
	switch now, err := hashFile(p); { // it may have been edited since the scan
	case err == nil:
		local[rel] = now
	case errors.Is(err, os.ErrNotExist):
		delete(local, rel)
	default:
		return err
	}
	if cur, here := local[rel]; here && cur != sum && cur != st.Files[rel].Local {
		copyRel := conflictName(rel, time.Now())
		cp, err := f.localPath(copyRel)
		if err != nil {
			return err
		}
		if err := os.Rename(p, cp); err != nil {
			return err
		}
		local[copyRel] = cur
		res.Conflicts++
		f.logf("%s changed on two devices; yours is now %s", rel, copyRel)
	}
	if local[rel] != sum {
		if err := os.MkdirAll(filepath.Dir(p), 0755); err != nil {
			return err
		}
		if err := os.Rename(tmp.Name(), p); err != nil {
			return err
		}
		res.Downloaded++
		f.logf("downloaded %s", rel)
	}
	local[rel] = sum
	st.Files[rel] = entry{Local: sum, Remote: hex.EncodeToString(cipherSum.Sum(nil)), FileID: ch.FileID}
	return nil
}

func conflictName(rel string, now time.Time) string {
	ext := filepath.Ext(rel)
	return strings.TrimSuffix(rel, ext) + " (conflict " + now.Format("2006-01-02 150405.000") + ")" + ext
}

func (f *Folder) push(rel, expect string) (entry, error) {
	p, err := f.localPath(rel)
	if err != nil {
		return entry{}, err
	}
	in, err := os.Open(p)
	if err != nil {
		return entry{}, err
	}
	defer in.Close()
	name, sum := f.Keys.remoteName(rel), sha256.New()
	pr, pw := io.Pipe()
	go func() {
		pw.CloseWithError(f.Keys.encrypt(pw, io.MultiReader(strings.NewReader(rel+"\n"), io.TeeReader(in, sum)), name))
	}()
	up, err := f.Client.upload(name, expect, pr)
	pr.Close()
	if err != nil {
		return entry{}, err
	}
	return entry{Local: hex.EncodeToString(sum.Sum(nil)), Remote: up.SHA256, FileID: up.ID}, nil
}

// Watch keeps syncing until stop is closed: at once when the cloud changes, and every interval for local edits.
func (f *Folder) Watch(stop <-chan struct{}, interval time.Duration) error {
	for {
		if _, err := f.Sync(); err != nil {
			if hasStatus(err, http.StatusUnauthorized) {
				return err
			}
			f.logf("sync failed, will retry: %v", err)
			select {
			case <-stop:
				return nil
			case <-time.After(interval):
				continue
			}
		}
		st, err := f.load()
		if err != nil {
			return err
		}
		remote := make(chan struct{})
		go func() {
			_, _, _ = f.Client.changes(st.Since, interval) // returns on a change or after the interval
			close(remote)
		}()
		select {
		case <-stop:
			return nil
		case <-remote:
		}
	}
}
