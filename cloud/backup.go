package main

import (
	"context"
	"crypto/hmac"
	"encoding/hex"
	"encoding/json"
	"errors"
	"fmt"
	"log"
	"net/http"
	"sort"
	"strings"
	"time"
)

const (
	minBackupInterval = 5
	maxBackupInterval = 60 * 24 * 31
	backupTimeout     = 30 * time.Minute
)

// SnapFile is a file as it was when a snapshot was taken.
type SnapFile struct {
	Path        string     `json:"path"`
	ContentType string     `json:"content_type"`
	Size        int64      `json:"size"`
	SHA256      string     `json:"sha256"`
	Chunks      []ChunkRef `json:"chunks"`
	ModifiedAt  time.Time  `json:"modified_at"`
}

// SnapStats says what a snapshot had to store compared with what was already there.
type SnapStats struct {
	FilesTotal   int   `json:"files_total"`
	FilesChanged int   `json:"files_changed"`
	FilesRemoved int   `json:"files_removed"`
	ChunksTotal  int   `json:"chunks_total"`
	ChunksNew    int   `json:"chunks_new"`
	BytesNew     int64 `json:"bytes_new"`
}

// Snapshot is a complete restore point. It is incremental in what it stores: content already held by
// an earlier snapshot on the same target is referenced, not copied.
type Snapshot struct {
	ID        string                `json:"id"`
	Owner     string                `json:"owner"`
	Subject   string                `json:"subject"` // account whose keys encrypt the chunks
	Target    string                `json:"target"`
	Parent    string                `json:"parent,omitempty"`
	Automatic bool                  `json:"automatic"`
	CreatedAt time.Time             `json:"created_at"`
	Files     []SnapFile            `json:"files"`
	Sections  map[string][]ChunkRef `json:"sections"`
	Stats     SnapStats             `json:"stats"`
}

func (sn *Snapshot) allChunks() []ChunkRef {
	var out []ChunkRef
	for _, f := range sn.Files {
		out = append(out, f.Chunks...)
	}
	for _, k := range sortedKeys(sn.Sections) {
		out = append(out, sn.Sections[k]...)
	}
	return out
}

func (sn *Snapshot) view() map[string]interface{} {
	kind := "incremental"
	if sn.Parent == "" {
		kind = "full"
	}
	return map[string]interface{}{"id": sn.ID, "target": sn.Target, "kind": kind, "parent": sn.Parent, "automatic": sn.Automatic,
		"created_at": sn.CreatedAt, "sections": append([]string{"files"}, sortedKeys(sn.Sections)...), "stats": sn.Stats}
}

// BackupSchedule is one account's automatic backup.
type BackupSchedule struct {
	Enabled         bool      `json:"enabled"`
	IntervalMinutes int       `json:"interval_minutes"`
	Target          string    `json:"target"`
	Keep            int       `json:"keep"`
	NextRun         time.Time `json:"next_run"`
	LastRun         time.Time `json:"last_run"`
	LastError       string    `json:"last_error,omitempty"`
}

// snapProfile is the part of an account record a backup carries. Credentials are never included.
type snapProfile struct {
	Profile Profile         `json:"profile"`
	Privacy PrivacySettings `json:"privacy"`
}

func (s *CloudServer) target(name string) (BackupTarget, error) {
	if t := s.targets[name]; t != nil {
		return t, nil
	}
	return nil, fail(http.StatusServiceUnavailable, "Backup target %q is not configured on this server", name)
}

// lockBackups allows one backup operation per account at a time.
func (s *CloudServer) lockBackups(user string) (func(), error) {
	s.mu.Lock()
	defer s.mu.Unlock()
	if s.backupBusy[user] {
		return nil, fail(http.StatusConflict, "Another backup operation is running for this account")
	}
	s.backupBusy[user] = true
	return func() {
		s.mu.Lock()
		delete(s.backupBusy, user)
		s.mu.Unlock()
	}, nil
}

func (s *CloudServer) newestSnapshotLocked(user, target, subject string) *Snapshot {
	var best *Snapshot
	for _, sn := range s.snapshots {
		if sn.Owner == user && sn.Target == target && sn.Subject == subject && (best == nil || sn.CreatedAt.After(best.CreatedAt)) {
			best = sn
		}
	}
	return best
}

func chunkKey(subject, hash string) string { return subject + "/chunks/" + hash }
func snapKey(subject, id string) string    { return subject + "/snapshots/" + id + ".enc" }

// backupSections serialises everything in the account that is not a file.
func (s *CloudServer) backupSectionsLocked(user string) (map[string][]byte, error) {
	blocks := []StoredBlock{}
	for _, b := range s.Blocks {
		if b.Owner == user {
			blocks = append(blocks, b)
		}
	}
	docs := []*Document{}
	for _, id := range sortedKeys(s.docs) {
		if s.docs[id].Owner == user {
			docs = append(docs, s.docs[id])
		}
	}
	rec := s.users[user]
	out := map[string][]byte{}
	for name, v := range map[string]interface{}{
		"sync": blocks, "documents": docs, "profile": snapProfile{Profile: rec.Profile, Privacy: rec.privacy()},
		"bookmarks": s.bookmarks[user], "vault": s.vaults[user],
	} {
		raw, err := json.Marshal(v)
		if err != nil {
			return nil, err
		}
		if string(raw) != "null" {
			out[name] = raw
		}
	}
	return out, nil
}

// createBackup takes a snapshot. The caller holds the account's backup lock.
func (s *CloudServer) createBackup(ctx context.Context, user, targetName string, automatic bool) (*Snapshot, error) {
	var ext BackupTarget
	if targetName != targetServer {
		t, err := s.target(targetName)
		if err != nil {
			return nil, err
		}
		ext = t
	}
	id, err := randomID("b-")
	if err != nil {
		return nil, err
	}
	sn := &Snapshot{ID: id, Owner: user, Target: targetName, Automatic: automatic, CreatedAt: s.nowFunc().UTC(), Sections: map[string][]ChunkRef{}}
	pins := s.newPins(user)
	defer pins.release()

	s.mu.Lock()
	sn.Subject = s.users[user].Subject
	previous := map[string]string{}
	if p := s.newestSnapshotLocked(user, targetName, sn.Subject); p != nil {
		sn.Parent = p.ID
		for _, f := range p.Files {
			previous[f.Path] = f.SHA256
		}
	}
	stored := map[string]bool{} // what this target already holds
	for _, p := range s.snapshots {
		if targetName == targetServer && p.Owner == user && p.Target == targetName {
			for _, c := range p.allChunks() {
				stored[c.H] = true
			}
		}
	}
	for _, f := range s.files {
		if f.Owner != user {
			continue
		}
		sn.Files = append(sn.Files, SnapFile{Path: f.Path, ContentType: f.ContentType, Size: f.Size, SHA256: f.SHA256, Chunks: f.Chunks, ModifiedAt: f.ModifiedAt})
		for _, c := range f.Chunks { // same critical section as the listing, so nothing can be collected in between
			s.chunks[user][c.H].pins++
			pins.refs = append(pins.refs, c)
		}
	}
	sections, err := s.backupSectionsLocked(user)
	s.mu.Unlock()
	if err != nil {
		return nil, err
	}
	if sn.Subject == "" {
		return nil, fail(http.StatusNotFound, "account no longer exists")
	}
	sort.Slice(sn.Files, func(i, j int) bool { return sn.Files[i].Path < sn.Files[j].Path })

	for _, name := range sortedKeys(sections) {
		for raw := sections[name]; len(raw) > 0; {
			n := min(len(raw), chunkSize)
			ref, _, err := pins.put(sn.Subject, raw[:n], ext == nil)
			if err != nil {
				return nil, err
			}
			sn.Sections[name] = append(sn.Sections[name], ref)
			raw = raw[n:]
		}
	}

	if ext != nil { // ask the target itself, so that objects deleted there are uploaded again
		keys, err := ext.List(ctx, sn.Subject+"/chunks/")
		if err != nil {
			return nil, targetFailure(err)
		}
		for _, k := range keys {
			stored[k[strings.LastIndexByte(k, '/')+1:]] = true
		}
	}
	s.fillStats(sn, previous)
	for _, c := range sn.allChunks() {
		sn.Stats.ChunksTotal++
		if stored[c.H] {
			continue
		}
		stored[c.H] = true
		sn.Stats.ChunksNew++
		sn.Stats.BytesNew += c.N
		if ext == nil {
			continue
		}
		sealed, err := s.sealedChunk(sn.Subject, c)
		if err != nil {
			return nil, err
		}
		if err := ext.Put(ctx, chunkKey(sn.Subject, c.H), sealed); err != nil {
			return nil, targetFailure(err)
		}
	}
	if ext != nil { // the manifest goes last: a backup that broke off never looks complete
		raw, err := json.Marshal(sn)
		if err != nil {
			return nil, err
		}
		sealed, err := EncryptGCM(s.deriveKey("snapshot", sn.Subject), raw)
		if err != nil {
			return nil, err
		}
		if err := ext.Put(ctx, snapKey(sn.Subject, sn.ID), sealed); err != nil {
			return nil, targetFailure(err)
		}
	}
	err = s.update(func() error {
		if s.users[user].Subject != sn.Subject {
			return fail(http.StatusNotFound, "account no longer exists")
		}
		s.snapshots[sn.ID] = sn
		if ext == nil {
			s.refChunksLocked(user, sn.allChunks())
		}
		return nil
	}, "snapshots")
	return sn, err
}

func (s *CloudServer) fillStats(sn *Snapshot, previous map[string]string) {
	seen := 0
	for _, f := range sn.Files {
		sn.Stats.FilesTotal++
		sum, had := previous[f.Path]
		if had {
			seen++
		}
		if !had || sum != f.SHA256 {
			sn.Stats.FilesChanged++
		}
	}
	sn.Stats.FilesRemoved = len(previous) - seen
}

// sealedChunk reads a chunk's ciphertext after checking that it is intact.
func (s *CloudServer) sealedChunk(subject string, c ChunkRef) ([]byte, error) {
	plain, err := s.readChunk(subject, c)
	if err != nil {
		return nil, err
	}
	return s.sealChunk(subject, plain)
}

func targetFailure(err error) error {
	log.Printf("backup target: %v", err)
	return fail(http.StatusBadGateway, "The backup target could not be reached or refused the request")
}

// deleteSnapshot removes a snapshot and whatever content only it used. The caller holds the backup lock.
func (s *CloudServer) deleteSnapshot(ctx context.Context, sn *Snapshot) error {
	if sn.Target != targetServer {
		ext, err := s.target(sn.Target)
		if err != nil {
			return err
		}
		needed := map[string]bool{}
		s.mu.RLock()
		for _, o := range s.snapshots {
			if o.ID != sn.ID && o.Target == sn.Target && o.Subject == sn.Subject {
				for _, c := range o.allChunks() {
					needed[c.H] = true
				}
			}
		}
		s.mu.RUnlock()
		if err := ext.Delete(ctx, snapKey(sn.Subject, sn.ID)); err != nil {
			return targetFailure(err)
		}
		for _, c := range sn.allChunks() {
			if !needed[c.H] {
				needed[c.H] = true
				if err := ext.Delete(ctx, chunkKey(sn.Subject, c.H)); err != nil {
					return targetFailure(err)
				}
			}
		}
	}
	return s.update(func() error {
		if s.snapshots[sn.ID] == nil {
			return nil
		}
		delete(s.snapshots, sn.ID)
		if sn.Target == targetServer {
			s.unrefChunksLocked(sn.Owner, sn.allChunks())
		}
		return nil
	}, "snapshots")
}

func (s *CloudServer) snapshotFor(user, id string) (*Snapshot, error) {
	s.mu.RLock()
	defer s.mu.RUnlock()
	sn := s.snapshots[id]
	if sn == nil || sn.Owner != user {
		return nil, fail(http.StatusNotFound, "Backup not found")
	}
	return sn, nil
}

func (s *CloudServer) backupCreate(w http.ResponseWriter, r *http.Request, user string) error {
	var req struct {
		Target string `json:"target"`
	}
	if r.ContentLength != 0 {
		if err := decodeBody(r, &req); err != nil {
			return err
		}
	}
	if req.Target == "" {
		req.Target = targetServer
	}
	unlock, err := s.lockBackups(user)
	if err != nil {
		return err
	}
	defer unlock()
	ctx, cancel := context.WithTimeout(r.Context(), backupTimeout)
	defer cancel()
	sn, err := s.createBackup(ctx, user, req.Target, false)
	if err != nil {
		return err
	}
	return s.reply(w, http.StatusCreated, "Backup created", sn.view())
}

func (s *CloudServer) backupList(w http.ResponseWriter, r *http.Request, user string) error {
	list := []*Snapshot{}
	targets := []string{targetServer}
	_ = s.view(func() error {
		for _, sn := range s.snapshots {
			if sn.Owner == user {
				list = append(list, sn)
			}
		}
		return nil
	})
	sort.Slice(list, func(i, j int) bool { return list[i].CreatedAt.Before(list[j].CreatedAt) })
	out := []map[string]interface{}{}
	for _, sn := range list {
		out = append(out, sn.view())
	}
	targets = append(targets, sortedKeys(s.targets)...)
	return s.reply(w, http.StatusOK, "Backups", map[string]interface{}{"backups": out, "available_targets": targets})
}

func (s *CloudServer) backupGet(w http.ResponseWriter, r *http.Request, user string) error {
	sn, err := s.snapshotFor(user, r.PathValue("id"))
	if err != nil {
		return err
	}
	files := []map[string]interface{}{}
	for _, f := range sn.Files {
		files = append(files, map[string]interface{}{"path": f.Path, "size": f.Size, "sha256": f.SHA256, "modified_at": f.ModifiedAt})
	}
	v := sn.view()
	v["files"] = files
	return s.reply(w, http.StatusOK, "Backup details", v)
}

func (s *CloudServer) backupDelete(w http.ResponseWriter, r *http.Request, user string) error {
	unlock, err := s.lockBackups(user)
	if err != nil {
		return err
	}
	defer unlock()
	sn, err := s.snapshotFor(user, r.PathValue("id"))
	if err != nil {
		return err
	}
	if err := s.deleteSnapshot(r.Context(), sn); err != nil {
		return err
	}
	return s.reply(w, http.StatusOK, "Backup deleted", nil)
}

type restoreRequest struct {
	Sections    []string `json:"sections"`     // default: all
	Paths       []string `json:"paths"`        // restore only these files
	DeleteExtra bool     `json:"delete_extra"` // also remove files that are not in the backup
}

func (s *CloudServer) backupRestore(w http.ResponseWriter, r *http.Request, user string) error {
	var req restoreRequest
	if r.ContentLength != 0 {
		if err := decodeBody(r, &req); err != nil {
			return err
		}
	}
	unlock, err := s.lockBackups(user)
	if err != nil {
		return err
	}
	defer unlock()
	sn, err := s.snapshotFor(user, r.PathValue("id"))
	if err != nil {
		return err
	}
	ctx, cancel := context.WithTimeout(r.Context(), backupTimeout)
	defer cancel()
	res, err := s.restoreBackup(ctx, user, sn, req)
	if err != nil {
		return err
	}
	return s.reply(w, http.StatusOK, "Backup restored", res)
}

func (s *CloudServer) fetchChunk(ctx context.Context, sn *Snapshot, c ChunkRef) ([]byte, error) {
	if sn.Target == targetServer {
		plain, err := s.readChunk(sn.Subject, c)
		if err != nil {
			log.Printf("restore: %v", err)
			return nil, fail(http.StatusUnprocessableEntity, "The backup is damaged")
		}
		return plain, nil
	}
	ext, err := s.target(sn.Target)
	if err != nil {
		return nil, err
	}
	sealed, err := ext.Get(ctx, chunkKey(sn.Subject, c.H))
	if errors.Is(err, errTargetNotFound) {
		return nil, fail(http.StatusUnprocessableEntity, "The backup is damaged: content is missing on the target")
	}
	if err != nil {
		return nil, targetFailure(err)
	}
	plain, err := s.openChunk(sn.Subject, c, sealed)
	if err != nil {
		log.Printf("restore: %v", err)
		return nil, fail(http.StatusUnprocessableEntity, "The backup is damaged")
	}
	return plain, nil
}

// restoreBackup reads and verifies everything first and only then changes the account.
func (s *CloudServer) restoreBackup(ctx context.Context, user string, sn *Snapshot, req restoreRequest) (map[string]interface{}, error) {
	want := map[string]bool{}
	for _, n := range req.Sections {
		if _, ok := sn.Sections[n]; !ok && n != "files" {
			return nil, fail(http.StatusBadRequest, "This backup has no section %q", n)
		}
		want[n] = true
	}
	all := len(req.Sections) == 0 && len(req.Paths) == 0
	paths := map[string]bool{}
	for _, p := range req.Paths {
		paths[p] = true
	}
	var files []SnapFile
	for _, f := range sn.Files {
		if all || want["files"] && len(paths) == 0 || paths[f.Path] {
			files = append(files, f)
			delete(paths, f.Path)
		}
	}
	if len(paths) > 0 {
		return nil, fail(http.StatusNotFound, "Not in this backup: %s", strings.Join(sortedKeys(paths), ", "))
	}

	s.mu.RLock()
	subject := s.users[user].Subject
	s.mu.RUnlock()
	pins := s.newPins(user)
	defer pins.release()
	for i := range files {
		refs := make([]ChunkRef, 0, len(files[i].Chunks))
		for _, c := range files[i].Chunks {
			if subject == sn.Subject { // no transfer when the content is still here and intact
				if err := pins.pin(c, true); err != nil {
					return nil, err
				}
				if _, err := s.readChunk(subject, c); err == nil {
					refs = append(refs, c)
					continue
				}
			}
			plain, err := s.fetchChunk(ctx, sn, c)
			if err != nil {
				return nil, err
			}
			ref, err := pins.replace(subject, plain)
			if err != nil {
				return nil, err
			}
			refs = append(refs, ref)
		}
		files[i].Chunks = refs
	}
	sections := map[string][]byte{}
	for name, refs := range sn.Sections {
		if !all && !want[name] {
			continue
		}
		for _, c := range refs {
			plain, err := s.fetchChunk(ctx, sn, c)
			if err != nil {
				return nil, err
			}
			sections[name] = append(sections[name], plain...)
		}
	}
	var (
		blocks []StoredBlock
		docs   []*Document
		marks  *BookmarkSet
		vault  *Vault
		prof   *snapProfile
	)
	for name, dst := range map[string]interface{}{"sync": &blocks, "documents": &docs, "bookmarks": &marks, "vault": &vault, "profile": &prof} {
		if raw, ok := sections[name]; ok {
			if err := json.Unmarshal(raw, dst); err != nil {
				return nil, fail(http.StatusUnprocessableEntity, "The backup is damaged")
			}
		}
	}
	ids := make([]string, len(files))
	for i := range ids {
		var err error
		if ids[i], err = randomID("f-"); err != nil {
			return nil, err
		}
	}

	restored, removed := 0, 0
	err := s.update(func() error {
		if s.users[user].Subject != subject {
			return fail(http.StatusNotFound, "account no longer exists")
		}
		inBackup := map[string]bool{}
		for i, sf := range files {
			inBackup[sf.Path] = true
			now := s.nowFunc().UTC()
			f := &FileRecord{ID: ids[i], Owner: user, Path: sf.Path, CreatedAt: now}
			old := s.fileByPathLocked(user, sf.Path)
			if old != nil {
				if old.SHA256 == sf.SHA256 && old.ContentType == sf.ContentType && sameChunks(old.Chunks, sf.Chunks) {
					continue
				}
				c := *old
				f = &c
			}
			f.ContentType, f.Size, f.SHA256, f.Chunks, f.ModifiedAt = sf.ContentType, sf.Size, sf.SHA256, sf.Chunks, sf.ModifiedAt
			f.Version++
			s.refChunksLocked(user, f.Chunks)
			if old != nil {
				s.unrefChunksLocked(user, old.Chunks)
			}
			s.files[f.ID] = f
			s.recordChangeLocked(f, false)
			restored++
		}
		if req.DeleteExtra && (all || want["files"]) && len(req.Paths) == 0 {
			for _, f := range s.files {
				if f.Owner == user && !inBackup[f.Path] {
					s.removeFileLocked(f)
					removed++
				}
			}
		}
		s.restoreSectionsLocked(user, sections, blocks, docs, marks, vault, prof)
		s.auditLocked(user, "backup_restored", sn.ID)
		return nil
	}, "files", "file_changes", "share_links", "cloud_ledger", "documents", "bookmarks", "vaults", "users", "audit")
	if err != nil {
		return nil, err
	}
	return map[string]interface{}{"backup_id": sn.ID, "files_in_scope": len(files), "files_restored": restored, "files_deleted": removed, "sections": sortedKeys(sections)}, nil
}

func sameChunks(a, b []ChunkRef) bool {
	if len(a) != len(b) {
		return false
	}
	for i := range a {
		if a[i] != b[i] {
			return false
		}
	}
	return true
}

// restoreSectionsLocked moves versioned records forward rather than back, so that clients holding newer
// revisions notice the change. Sharing that has been revoked since the backup stays revoked.
func (s *CloudServer) restoreSectionsLocked(user string, have map[string][]byte, blocks []StoredBlock, docs []*Document, marks *BookmarkSet, vault *Vault, prof *snapProfile) {
	if _, ok := have["sync"]; ok {
		s.replaceBlocksLocked(user, blocks)
	}
	for _, d := range docs {
		if len(d.Revisions) == 0 {
			continue
		}
		h, cur := d.head(), s.docs[d.ID]
		switch {
		case cur == nil:
			s.docs[d.ID] = &Document{ID: d.ID, Owner: user, CreatedAt: d.CreatedAt, Revisions: d.Revisions}
		case cur.Owner == user && (cur.head().Title != h.Title || cur.head().Content != h.Content):
			s.appendRevisionLocked(cur, h.Title, h.Content, user)
		}
	}
	if marks != nil {
		next := &BookmarkSet{Items: map[string]Bookmark{}}
		if cur := s.bookmarks[user]; cur != nil {
			next.Revision = cur.Revision
			for id, b := range cur.Items { // gone unless the backup has it
				next.Items[id] = Bookmark{ID: id, Deleted: true, Version: b.Version, UpdatedAt: b.UpdatedAt}
			}
		}
		next.Revision = max(next.Revision, marks.Revision) + 1
		for id, b := range marks.Items {
			next.Items[id] = b
		}
		for id, b := range next.Items {
			b.Version, b.UpdatedAt = next.Revision, s.nowFunc().UTC()
			next.Items[id] = b
		}
		s.bookmarks[user] = next
	}
	if vault.head() > 0 {
		v := vault.Versions[len(vault.Versions)-1]
		if cur := s.vaults[user]; cur.head() == 0 || cur.Versions[len(cur.Versions)-1].Blob != v.Blob {
			s.putVaultLocked(user, v.Blob, v.KDF)
		}
	}
	if prof != nil {
		u := s.users[user]
		email, verified := u.Profile.Email, u.EmailVerified
		u.Profile = prof.Profile
		u.EmailVerified = verified && email == u.Profile.Email
		p := prof.Privacy
		u.Privacy = &p
		s.users[user] = u
	}
}

func (s *CloudServer) replaceBlocksLocked(user string, blocks []StoredBlock) {
	kept := make([]StoredBlock, 0, len(s.Blocks))
	for _, b := range s.Blocks {
		if b.Owner != user {
			kept = append(kept, b)
		}
	}
	s.Blocks = kept
	for _, b := range blocks {
		b.ID, b.Owner = s.nextBlockIDLocked(), user
		s.Blocks = append(s.Blocks, b)
	}
}

// replace stores restored content, overwriting a damaged copy of the same chunk if there is one.
func (p *chunkPins) replace(subject string, plain []byte) (ChunkRef, error) {
	ref, fresh, err := p.put(subject, plain, true)
	if err != nil || fresh {
		return ref, err
	}
	if _, err := p.s.readChunk(subject, ref); err == nil {
		return ref, nil
	}
	sealed, err := p.s.sealChunk(subject, plain)
	if err != nil {
		return ref, err
	}
	return ref, writeFileUnique(p.s.chunkPath(subject, ref.H), sealed)
}

func (s *CloudServer) scheduleGet(w http.ResponseWriter, r *http.Request, user string) error {
	var out BackupSchedule
	_ = s.view(func() error {
		if c := s.schedules[user]; c != nil {
			out = *c
		}
		return nil
	})
	return s.reply(w, http.StatusOK, "Backup schedule", out)
}

func (s *CloudServer) schedulePut(w http.ResponseWriter, r *http.Request, user string) error {
	var req BackupSchedule
	if err := decodeBody(r, &req); err != nil {
		return err
	}
	if req.Target == "" {
		req.Target = targetServer
	}
	if req.Keep == 0 {
		req.Keep = 7
	}
	if req.IntervalMinutes == 0 {
		req.IntervalMinutes = 24 * 60
	}
	if req.IntervalMinutes < minBackupInterval || req.IntervalMinutes > maxBackupInterval || req.Keep < 1 || req.Keep > 365 {
		return fail(http.StatusBadRequest, "interval_minutes must be %d to %d and keep 1 to 365", minBackupInterval, maxBackupInterval)
	}
	if req.Target != targetServer {
		if _, err := s.target(req.Target); err != nil {
			return err
		}
	}
	out := BackupSchedule{Enabled: req.Enabled, IntervalMinutes: req.IntervalMinutes, Target: req.Target, Keep: req.Keep}
	if err := s.update(func() error {
		if old := s.schedules[user]; old != nil {
			out.LastRun, out.LastError = old.LastRun, old.LastError
		}
		if out.Enabled {
			out.NextRun = s.nowFunc().UTC().Add(time.Duration(out.IntervalMinutes) * time.Minute)
		}
		c := out
		s.schedules[user] = &c
		return nil
	}, "schedules"); err != nil {
		return err
	}
	return s.reply(w, http.StatusOK, "Backup schedule saved", out)
}

// runDueBackups takes every automatic backup whose time has come, then applies its retention.
func (s *CloudServer) runDueBackups() {
	now := s.nowFunc()
	due := []string{}
	s.mu.RLock()
	for user, c := range s.schedules {
		if c.Enabled && !now.Before(c.NextRun) {
			due = append(due, user)
		}
	}
	s.mu.RUnlock()
	sort.Strings(due)
	for _, user := range due {
		select {
		case <-s.stop:
			return
		default:
			s.runScheduledBackup(user)
		}
	}
}

func (s *CloudServer) runScheduledBackup(user string) {
	unlock, err := s.lockBackups(user)
	if err != nil {
		return // busy: the next tick tries again
	}
	defer unlock()
	s.mu.RLock()
	c := s.schedules[user]
	s.mu.RUnlock()
	if c == nil || !c.Enabled {
		return
	}
	ctx, cancel := context.WithTimeout(context.Background(), backupTimeout)
	defer cancel()
	go func() { // shutting down cancels a transfer in progress
		select {
		case <-s.stop:
			cancel()
		case <-ctx.Done():
		}
	}()
	_, err = s.createBackup(ctx, user, c.Target, true)
	if err == nil {
		err = s.pruneBackups(ctx, user, c.Target, c.Keep)
	}
	now := s.nowFunc().UTC()
	saveErr := s.update(func() error {
		cur := s.schedules[user]
		if cur == nil {
			return nil
		}
		n := *cur
		n.LastRun, n.LastError = now, ""
		n.NextRun = now.Add(time.Duration(n.IntervalMinutes) * time.Minute)
		if err != nil {
			n.LastError = publicMessage(err)
		}
		s.schedules[user] = &n
		return nil
	}, "schedules")
	if saveErr != nil {
		log.Printf("scheduled backup: %v", saveErr)
	}
}

func publicMessage(err error) string {
	var ae *apiError
	if errors.As(err, &ae) {
		return ae.msg
	}
	log.Printf("scheduled backup: %v", err)
	return "Internal error"
}

// pruneBackups keeps the newest automatic backups of a target. Backups made by hand are never pruned.
func (s *CloudServer) pruneBackups(ctx context.Context, user, target string, keep int) error {
	var auto []*Snapshot
	s.mu.RLock()
	for _, sn := range s.snapshots {
		if sn.Owner == user && sn.Target == target && sn.Automatic {
			auto = append(auto, sn)
		}
	}
	s.mu.RUnlock()
	sort.Slice(auto, func(i, j int) bool { return auto[i].CreatedAt.After(auto[j].CreatedAt) })
	for i := keep; i < len(auto); i++ {
		if err := s.deleteSnapshot(ctx, auto[i]); err != nil {
			return err
		}
	}
	return nil
}

// restoreKey proves ownership of an account's external backups to another server with the same secret,
// for when this server's own data is lost.
func (s *CloudServer) restoreKey(subject string) string {
	return subject + "." + hex.EncodeToString(s.deriveKey("restore-key", subject))
}

func (s *CloudServer) backupRestoreKey(w http.ResponseWriter, r *http.Request, user string) error {
	var req struct {
		Password string `json:"password"`
		TOTPCode string `json:"totp_code"`
	}
	if err := decodeBody(r, &req); err != nil {
		return err
	}
	if err := s.confirmPassword(r, user, req.Password, req.TOTPCode); err != nil {
		return err
	}
	s.mu.RLock()
	subject := s.users[user].Subject
	s.mu.RUnlock()
	return s.reply(w, http.StatusOK, "Keep this key offline: with the server secret it opens your external backups",
		map[string]string{"restore_key": s.restoreKey(subject)})
}

// backupImport lists an external target and adopts the backups that the restore key covers.
func (s *CloudServer) backupImport(w http.ResponseWriter, r *http.Request, user string) error {
	var req struct {
		Target     string `json:"target"`
		RestoreKey string `json:"restore_key"`
	}
	if err := decodeBody(r, &req); err != nil {
		return err
	}
	ok, err := s.guard(r, "restore-key", user)
	if err != nil {
		return err
	}
	subject, _, _ := strings.Cut(req.RestoreKey, ".")
	if !hmac.Equal([]byte(req.RestoreKey), []byte(s.restoreKey(subject))) {
		return fail(http.StatusForbidden, "The restore key is not valid for this server")
	}
	ok()
	ext, err := s.target(req.Target)
	if err != nil {
		return err
	}
	unlock, err := s.lockBackups(user)
	if err != nil {
		return err
	}
	defer unlock()
	keys, err := ext.List(r.Context(), subject+"/snapshots/")
	if err != nil {
		return targetFailure(err)
	}
	found := []*Snapshot{}
	for _, k := range keys {
		sealed, err := ext.Get(r.Context(), k)
		if err != nil {
			return targetFailure(err)
		}
		sn, err := s.openManifest(subject, sealed)
		if err != nil {
			log.Printf("import: %v", err)
			return fail(http.StatusUnprocessableEntity, "A backup on the target is damaged")
		}
		sn.Owner, sn.Target = user, req.Target
		found = append(found, sn)
	}
	added := 0
	if err := s.update(func() error {
		for _, sn := range found {
			if s.snapshots[sn.ID] == nil {
				s.snapshots[sn.ID] = sn
				added++
			}
		}
		return nil
	}, "snapshots"); err != nil {
		return err
	}
	return s.reply(w, http.StatusOK, "Backups imported", map[string]int{"found": len(found), "added": added})
}

func (s *CloudServer) openManifest(subject string, sealed []byte) (*Snapshot, error) {
	raw, err := DecryptGCM(s.deriveKey("snapshot", subject), sealed)
	if err != nil {
		return nil, err
	}
	var sn Snapshot
	if err := json.Unmarshal(raw, &sn); err != nil {
		return nil, err
	}
	if sn.Subject != subject {
		return nil, fmt.Errorf("manifest %s belongs to another account", sn.ID)
	}
	for _, c := range sn.allChunks() {
		if !chunkName.MatchString(c.H) {
			return nil, fmt.Errorf("manifest %s has an invalid chunk", sn.ID)
		}
	}
	return &sn, nil
}
