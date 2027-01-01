package main

import (
	"crypto/sha256"
	"encoding/hex"
	"errors"
	"io"
	"mime"
	"net/http"
	"path"
	"sort"
	"strings"
	"time"
	"unicode"
	"unicode/utf8"
)

// FileRecord describes a stored file. Its content lives in encrypted, content-addressed chunks.
type FileRecord struct {
	ID          string     `json:"id"`
	Owner       string     `json:"owner"`
	Path        string     `json:"path"`
	ContentType string     `json:"content_type"`
	Size        int64      `json:"size"`
	SHA256      string     `json:"sha256"`
	Version     int        `json:"version"`
	Chunks      []ChunkRef `json:"chunks"`
	ACL         ACL        `json:"acl"`
	CreatedAt   time.Time  `json:"created_at"`
	ModifiedAt  time.Time  `json:"modified_at"`
}

// FileChange is one entry of the change feed that sync clients follow.
type FileChange struct {
	Seq     int64  `json:"seq"`
	FileID  string `json:"file_id"`
	Path    string `json:"path"`
	Deleted bool   `json:"deleted,omitempty"`
	Version int    `json:"version,omitempty"`
	Size    int64  `json:"size"`
	SHA256  string `json:"sha256,omitempty"`
}

type fileView struct {
	ID          string    `json:"id"`
	Owner       string    `json:"owner"`
	Path        string    `json:"path"`
	ContentType string    `json:"content_type"`
	Size        int64     `json:"size"`
	SHA256      string    `json:"sha256"`
	Version     int       `json:"version"`
	Permission  string    `json:"permission"`
	SharedWith  *ACL      `json:"shared_with,omitempty"`
	CreatedAt   time.Time `json:"created_at"`
	ModifiedAt  time.Time `json:"modified_at"`
}

func (s *CloudServer) fileViewLocked(f *FileRecord, user string) fileView {
	v := fileView{ID: f.ID, Owner: f.Owner, Path: f.Path, ContentType: f.ContentType, Size: f.Size, SHA256: f.SHA256,
		Version: f.Version, CreatedAt: f.CreatedAt, ModifiedAt: f.ModifiedAt, Permission: s.permLocked(f.Owner, f.ACL, user)}
	if v.Permission == permOwner {
		acl := f.ACL
		v.SharedWith = &acl
	}
	return v
}

// cleanFilePath accepts a relative slash-separated path and rejects anything a client could be tricked into
// writing outside its sync folder. The server itself never uses it as a disk path.
func cleanFilePath(p string) (string, error) {
	bad := fail(http.StatusBadRequest, "Invalid file path")
	if p == "" || len(p) > 1024 || !utf8.ValidString(p) || strings.HasPrefix(p, "/") || strings.ContainsAny(p, `\:`) {
		return "", bad
	}
	for _, r := range p {
		if unicode.IsControl(r) {
			return "", bad
		}
	}
	for _, seg := range strings.Split(p, "/") {
		if seg == "" || seg == "." || seg == ".." || len(seg) > 255 {
			return "", bad
		}
	}
	return p, nil
}

func etag(sha string) string { return `"` + sha + `"` }

func (s *CloudServer) fileByPathLocked(owner, p string) *FileRecord {
	for _, f := range s.files {
		if f.Owner == owner && f.Path == p {
			return f
		}
	}
	return nil
}

// fileForLocked hides files the user may not see behind the same 404 as files that do not exist.
func (s *CloudServer) fileForLocked(id, user string, perms ...string) (*FileRecord, error) {
	f := s.files[id]
	if f == nil {
		return nil, fail(http.StatusNotFound, "File not found")
	}
	got := s.permLocked(f.Owner, f.ACL, user)
	if got == permNone {
		return nil, fail(http.StatusNotFound, "File not found")
	}
	for _, p := range perms {
		if p == got {
			return f, nil
		}
	}
	if len(perms) > 0 {
		return nil, fail(http.StatusForbidden, "You do not have permission to do that")
	}
	return f, nil
}

func (s *CloudServer) recordChangeLocked(f *FileRecord, deleted bool) {
	log := s.fileChanges[f.Owner]
	var seq int64 = 1
	if n := len(log); n > 0 {
		seq = log[n-1].Seq + 1
	}
	c := FileChange{Seq: seq, FileID: f.ID, Path: f.Path, Deleted: deleted}
	if !deleted {
		c.Version, c.Size, c.SHA256 = f.Version, f.Size, f.SHA256
	}
	kept := make([]FileChange, 0, len(log)+1)
	for _, old := range log { // one entry per path is enough to converge
		if old.Path != f.Path {
			kept = append(kept, old)
		}
	}
	s.fileChanges[f.Owner] = append(kept, c)
}

// storeContent streams r into pinned chunks.
func (s *CloudServer) storeContent(pins *chunkPins, subject string, r io.Reader) (refs []ChunkRef, size int64, sum string, err error) {
	h := sha256.New()
	buf := make([]byte, chunkSize)
	for {
		n, rerr := io.ReadFull(r, buf)
		if n > 0 {
			if size += int64(n); size > s.maxUpload {
				return nil, 0, "", fail(http.StatusRequestEntityTooLarge, "File is larger than the %d byte limit", s.maxUpload)
			}
			h.Write(buf[:n])
			ref, _, perr := pins.put(subject, buf[:n], true)
			if perr != nil {
				return nil, 0, "", perr
			}
			refs = append(refs, ref)
		}
		if errors.Is(rerr, io.EOF) || errors.Is(rerr, io.ErrUnexpectedEOF) {
			break
		}
		if rerr != nil {
			return nil, 0, "", fail(http.StatusBadRequest, "Upload was interrupted")
		}
	}
	return refs, size, hex.EncodeToString(h.Sum(nil)), nil
}

func checkPreconditions(r *http.Request, f *FileRecord) error {
	if m := r.Header.Get("If-Match"); m != "" && (f == nil || (m != "*" && m != etag(f.SHA256))) {
		return fail(http.StatusPreconditionFailed, "The file changed since you last read it")
	}
	if r.Header.Get("If-None-Match") == "*" && f != nil {
		return fail(http.StatusPreconditionFailed, "A file already exists at that path")
	}
	return nil
}

func uploadContentType(r *http.Request, p string) string {
	ct := r.Header.Get("Content-Type")
	if mt, _, err := mime.ParseMediaType(ct); err != nil || mt == "application/x-www-form-urlencoded" {
		if ct = mime.TypeByExtension(path.Ext(p)); ct == "" {
			ct = "application/octet-stream"
		}
	}
	return ct
}

// writeFile stores the request body as owner's file at p (or the existing file id) and returns its record.
func (s *CloudServer) writeFile(r *http.Request, user, owner, p, id string) (fileView, bool, error) {
	var view fileView
	s.mu.RLock()
	subject := s.users[owner].Subject
	cur := s.files[id]
	if id == "" {
		cur = s.fileByPathLocked(owner, p)
	}
	err := checkPreconditions(r, cur)
	s.mu.RUnlock()
	if err != nil {
		return view, false, err
	}
	pins := s.newPins(owner)
	defer pins.release()
	refs, size, sum, err := s.storeContent(pins, subject, r.Body)
	if err != nil {
		return view, false, err
	}
	ct := uploadContentType(r, p)
	newID, err := randomID("f-")
	if err != nil {
		return view, false, err
	}
	created := false
	err = s.update(func() error {
		if s.users[owner].Subject != subject {
			return fail(http.StatusUnauthorized, "account no longer exists")
		}
		var old *FileRecord
		if id != "" { // permission may have been revoked during the upload
			if old, err = s.fileForLocked(id, user, permOwner, permWrite); err != nil {
				return err
			}
		} else {
			old = s.fileByPathLocked(owner, p)
		}
		if err := checkPreconditions(r, old); err != nil {
			return err
		}
		now := s.nowFunc().UTC()
		f := &FileRecord{ID: newID, Owner: owner, Path: p, CreatedAt: now}
		if old != nil {
			c := *old
			f = &c
		}
		created = old == nil
		f.ContentType, f.Size, f.SHA256, f.Chunks, f.ModifiedAt = ct, size, sum, refs, now
		f.Version++
		s.refChunksLocked(owner, refs)
		if old != nil {
			s.unrefChunksLocked(owner, old.Chunks)
		}
		s.files[f.ID] = f
		s.recordChangeLocked(f, false)
		view = s.fileViewLocked(f, user)
		return nil
	}, "files", "file_changes")
	return view, created, err
}

func (s *CloudServer) fileUpload(w http.ResponseWriter, r *http.Request, user string) error {
	p, err := cleanFilePath(r.URL.Query().Get("path"))
	if err != nil {
		return err
	}
	v, created, err := s.writeFile(r, user, user, p, "")
	if err != nil {
		return err
	}
	w.Header().Set("ETag", etag(v.SHA256))
	if created {
		return s.reply(w, http.StatusCreated, "File stored", v)
	}
	return s.reply(w, http.StatusOK, "File updated", v)
}

func (s *CloudServer) fileReplace(w http.ResponseWriter, r *http.Request, user string) error {
	var f FileRecord
	if err := s.view(func() error {
		rec, err := s.fileForLocked(r.PathValue("id"), user, permOwner, permWrite)
		if err == nil {
			f = *rec
		}
		return err
	}); err != nil {
		return err
	}
	v, _, err := s.writeFile(r, user, f.Owner, f.Path, f.ID)
	if err != nil {
		return err
	}
	w.Header().Set("ETag", etag(v.SHA256))
	return s.reply(w, http.StatusOK, "File updated", v)
}

func (s *CloudServer) fileList(w http.ResponseWriter, r *http.Request, user string) error {
	prefix, shared := r.URL.Query().Get("prefix"), r.URL.Query().Get("shared") == "true"
	out := []fileView{}
	_ = s.view(func() error {
		for _, f := range s.files {
			perm := s.permLocked(f.Owner, f.ACL, user)
			if perm == permNone || (perm == permOwner) == shared || !strings.HasPrefix(f.Path, prefix) {
				continue
			}
			out = append(out, s.fileViewLocked(f, user))
		}
		return nil
	})
	sort.Slice(out, func(i, j int) bool {
		return out[i].Path < out[j].Path || (out[i].Path == out[j].Path && out[i].ID < out[j].ID)
	})
	return s.reply(w, http.StatusOK, "Files listed", map[string]interface{}{"files": out})
}

func (s *CloudServer) fileInfo(w http.ResponseWriter, r *http.Request, user string) error {
	var v fileView
	if err := s.view(func() error {
		f, err := s.fileForLocked(r.PathValue("id"), user)
		if err == nil {
			v = s.fileViewLocked(f, user)
		}
		return err
	}); err != nil {
		return err
	}
	return s.reply(w, http.StatusOK, "File details", v)
}

// fileChangesFeed lets a sync client fetch only what changed, optionally waiting for the next change.
func (s *CloudServer) fileChangesFeed(w http.ResponseWriter, r *http.Request, user string) error {
	since, err := queryInt(r, "since")
	if err != nil {
		return err
	}
	out := []FileChange{}
	next := since
	if err := s.poll(r, func() bool {
		out = out[:0]
		for _, c := range s.fileChanges[user] {
			if c.Seq > since && len(out) < maxListPage {
				out = append(out, c)
				next = c.Seq
			}
		}
		return len(out) > 0
	}); err != nil {
		return err
	}
	return s.reply(w, http.StatusOK, "File changes", map[string]interface{}{"changes": out, "next": next})
}

func (s *CloudServer) fileRename(w http.ResponseWriter, r *http.Request, user string) error {
	var req struct {
		Path string `json:"path"`
	}
	if err := decodeBody(r, &req); err != nil {
		return err
	}
	p, err := cleanFilePath(req.Path)
	if err != nil {
		return err
	}
	var v fileView
	if err := s.update(func() error {
		f, err := s.fileForLocked(r.PathValue("id"), user, permOwner)
		if err != nil {
			return err
		}
		if f.Path != p {
			if s.fileByPathLocked(user, p) != nil {
				return fail(http.StatusConflict, "A file already exists at that path")
			}
			s.recordChangeLocked(f, true)
			c := *f
			c.Path, c.ModifiedAt = p, s.nowFunc().UTC()
			s.files[f.ID] = &c
			s.recordChangeLocked(&c, false)
			f = &c
		}
		v = s.fileViewLocked(f, user)
		return nil
	}, "files", "file_changes"); err != nil {
		return err
	}
	return s.reply(w, http.StatusOK, "File renamed", v)
}

func (s *CloudServer) removeFileLocked(f *FileRecord) {
	delete(s.files, f.ID)
	s.unrefChunksLocked(f.Owner, f.Chunks)
	for h, l := range s.shareLinks {
		if l.FileID == f.ID {
			delete(s.shareLinks, h)
		}
	}
	s.recordChangeLocked(f, true)
}

func (s *CloudServer) fileDelete(w http.ResponseWriter, r *http.Request, user string) error {
	if err := s.update(func() error {
		f, err := s.fileForLocked(r.PathValue("id"), user, permOwner)
		if err != nil {
			return err
		}
		if err := checkPreconditions(r, f); err != nil {
			return err
		}
		s.removeFileLocked(f)
		return nil
	}, "files", "file_changes", "share_links"); err != nil {
		return err
	}
	return s.reply(w, http.StatusOK, "File deleted", nil)
}

func (s *CloudServer) fileDownload(w http.ResponseWriter, r *http.Request, user string) error {
	var f FileRecord
	if err := s.view(func() error {
		rec, err := s.fileForLocked(r.PathValue("id"), user)
		if err == nil {
			f = *rec
		}
		return err
	}); err != nil {
		return err
	}
	return s.serveFile(w, r, f)
}

// inlineMedia are the types a browser may play in place; everything else is a download.
func inlineMedia(ct string) bool {
	mt, _, _ := mime.ParseMediaType(ct)
	return strings.HasPrefix(mt, "audio/") || strings.HasPrefix(mt, "video/") || (strings.HasPrefix(mt, "image/") && mt != "image/svg+xml")
}

// serveFile streams content with Range, If-Range and conditional request support.
func (s *CloudServer) serveFile(w http.ResponseWriter, r *http.Request, f FileRecord) error {
	pins := s.newPins(f.Owner)
	defer pins.release()
	var subject string
	s.mu.RLock()
	subject = s.users[f.Owner].Subject
	s.mu.RUnlock()
	for _, ref := range f.Chunks { // a delete during a long stream must not truncate it
		if err := pins.pin(ref, false); err != nil {
			return err
		}
	}
	if len(f.Chunks) > 0 { // fail with a proper status while that is still possible
		if _, err := s.readChunk(subject, f.Chunks[0]); err != nil {
			return err
		}
	}
	h := w.Header()
	disposition := "attachment"
	if inlineMedia(f.ContentType) {
		disposition = "inline"
	}
	h.Set("Content-Type", f.ContentType)
	h.Set("Content-Disposition", mime.FormatMediaType(disposition, map[string]string{"filename": path.Base(f.Path)}))
	h.Set("X-Content-Type-Options", "nosniff")
	h.Set("Content-Security-Policy", "sandbox; default-src 'none'")
	h.Set("Cache-Control", "private, no-cache")
	h.Set("ETag", etag(f.SHA256))
	http.ServeContent(w, r, "", f.ModifiedAt, s.newChunkReader(subject, f.Chunks, f.Size))
	return nil
}

func (s *CloudServer) storageUsage(w http.ResponseWriter, r *http.Request, user string) error {
	data := map[string]int64{}
	_ = s.view(func() error {
		var logical, stored int64
		for _, f := range s.files {
			if f.Owner == user {
				logical += f.Size
			}
		}
		for _, c := range s.chunks[user] {
			stored += c.size
		}
		data["used_bytes"], data["quota_bytes"] = s.usageLocked(user), s.quotaLocked(user)
		data["file_bytes"], data["stored_chunk_bytes"] = logical, stored
		return nil
	})
	return s.reply(w, http.StatusOK, "Storage usage", data)
}
