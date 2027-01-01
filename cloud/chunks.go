package main

import (
	"crypto/hmac"
	"crypto/sha256"
	"encoding/hex"
	"errors"
	"fmt"
	"io"
	"net/http"
	"os"
	"path/filepath"
	"regexp"
	"strconv"
)

const (
	chunkSize        = 1 << 20
	defaultQuota     = 5 << 30
	defaultMaxUpload = 10 << 30
)

// ChunkRef names one piece of content. H is keyed with a per-account secret, so equal content
// deduplicates inside an account and file names on disk reveal nothing about it.
type ChunkRef struct {
	H string `json:"h"`
	N int64  `json:"n"`
}

type chunkInfo struct {
	size int64
	refs int // files and server-side snapshots
	pins int // uploads, backups and restores in progress
}

var chunkName = regexp.MustCompile(`^[0-9a-f]{64}$`)

func envBytes(name string, def int64) int64 {
	if n, err := strconv.ParseInt(os.Getenv(name), 10, 64); err == nil && n > 0 {
		return n
	}
	return def
}

func (s *CloudServer) objectsDir() string { return filepath.Join(s.dataDir, "objects") }

func (s *CloudServer) chunkPath(subject, hash string) string {
	return filepath.Join(s.objectsDir(), subject, hash[:2], hash)
}

func (s *CloudServer) chunkOwnerDir(path string) string {
	return filepath.Base(filepath.Dir(filepath.Dir(path)))
}

// accountGone reports whether user no longer names the account that subject identified.
func (s *CloudServer) accountGone(user, subject string) bool {
	s.mu.RLock()
	defer s.mu.RUnlock()
	return s.users[user].Subject != subject
}

func (s *CloudServer) chunkHash(subject string, plain []byte) string {
	mac := hmac.New(sha256.New, s.deriveKey("chunk-address", subject))
	mac.Write(plain)
	return hex.EncodeToString(mac.Sum(nil))
}

func (s *CloudServer) sealChunk(subject string, plain []byte) ([]byte, error) {
	return EncryptGCM(s.deriveKey("chunk-data", subject), plain)
}

// openChunk decrypts a chunk and proves that it is the content the reference names.
func (s *CloudServer) openChunk(subject string, ref ChunkRef, sealed []byte) ([]byte, error) {
	plain, err := DecryptGCM(s.deriveKey("chunk-data", subject), sealed)
	if err != nil {
		return nil, fmt.Errorf("chunk %s: %w", ref.H, err)
	}
	if int64(len(plain)) != ref.N || !hmac.Equal([]byte(s.chunkHash(subject, plain)), []byte(ref.H)) {
		return nil, fmt.Errorf("chunk %s does not match its address", ref.H)
	}
	return plain, nil
}

func (s *CloudServer) readChunk(subject string, ref ChunkRef) ([]byte, error) {
	if !chunkName.MatchString(ref.H) {
		return nil, errors.New("invalid chunk reference")
	}
	sealed, err := os.ReadFile(s.chunkPath(subject, ref.H))
	if err != nil {
		return nil, err
	}
	return s.openChunk(subject, ref, sealed)
}

func (s *CloudServer) quotaLocked(user string) int64 {
	if q := s.users[user].QuotaBytes; q > 0 {
		return q
	}
	return s.defaultQuota
}

// usageLocked is what the account occupies: deduplicated file content, snapshots and synced records.
func (s *CloudServer) usageLocked(user string) int64 {
	var n int64
	for _, c := range s.chunks[user] {
		n += c.size
	}
	for i := range s.Blocks {
		if s.Blocks[i].Owner == user {
			n += int64(len(s.Blocks[i].Payload))
		}
	}
	for i := range s.messages {
		if s.messages[i].From == user {
			n += int64(len(s.messages[i].Ciphertext))
		}
	}
	for _, c := range s.chats {
		for i := range c.Messages {
			if c.Messages[i].From == user {
				n += int64(len(c.Messages[i].Ciphertext))
			}
		}
	}
	for _, d := range s.docs {
		if d.Owner == user {
			for i := range d.Revisions {
				n += int64(len(d.Revisions[i].Content))
			}
		}
	}
	if v := s.vaults[user]; v != nil {
		for i := range v.Versions {
			n += int64(len(v.Versions[i].Blob))
		}
	}
	if b := s.bookmarks[user]; b != nil {
		for _, it := range b.Items {
			n += int64(len(it.URL) + len(it.Title) + len(it.Folder))
		}
	}
	return n
}

func (s *CloudServer) reserveLocked(user string, add int64) error {
	if used, quota := s.usageLocked(user), s.quotaLocked(user); used+add > quota {
		return failData(http.StatusRequestEntityTooLarge,
			map[string]int64{"used_bytes": used, "quota_bytes": quota, "requested_bytes": add}, "Storage quota exceeded")
	}
	return nil
}

// chunkPins tracks chunks held by one operation until it commits or gives up.
type chunkPins struct {
	s    *CloudServer
	user string
	refs []ChunkRef
}

func (s *CloudServer) newPins(user string) *chunkPins { return &chunkPins{s: s, user: user} }

// pin keeps an existing or about-to-be-written chunk from being collected.
func (p *chunkPins) pin(ref ChunkRef, enforceQuota bool) error {
	p.s.mu.Lock()
	defer p.s.mu.Unlock()
	if p.s.users[p.user].Username == "" {
		return fail(http.StatusUnauthorized, "account no longer exists")
	}
	m := p.s.chunks[p.user]
	if m == nil {
		m = make(map[string]*chunkInfo)
		p.s.chunks[p.user] = m
	}
	c := m[ref.H]
	if c == nil {
		if enforceQuota {
			if err := p.s.reserveLocked(p.user, ref.N); err != nil {
				return err
			}
		}
		c = &chunkInfo{size: ref.N}
		m[ref.H] = c
	}
	c.pins++
	p.refs = append(p.refs, ref)
	return nil
}

// put stores content as a pinned chunk, writing it only when the account does not hold it yet.
func (p *chunkPins) put(subject string, plain []byte, enforceQuota bool) (ChunkRef, bool, error) {
	ref := ChunkRef{H: p.s.chunkHash(subject, plain), N: int64(len(plain))}
	if err := p.pin(ref, enforceQuota); err != nil {
		return ref, false, err
	}
	path := p.s.chunkPath(subject, ref.H)
	if _, err := os.Stat(path); err == nil {
		return ref, false, nil
	}
	sealed, err := p.s.sealChunk(subject, plain)
	if err != nil {
		return ref, false, err
	}
	if err := writeFileUnique(path, sealed); err != nil {
		return ref, false, err
	}
	if p.s.accountGone(p.user, p.s.chunkOwnerDir(path)) { // deleted while this chunk was being written
		_ = os.Remove(path)
		return ref, false, fail(http.StatusUnauthorized, "account no longer exists")
	}
	return ref, true, nil
}

// release drops the pins and deletes chunks nothing refers to any more.
func (p *chunkPins) release() {
	p.s.mu.Lock()
	defer p.s.mu.Unlock()
	for _, ref := range p.refs {
		if c := p.s.chunks[p.user][ref.H]; c != nil {
			c.pins--
			p.s.collectLocked(p.user, ref.H)
		}
	}
	p.refs = nil
	p.s.emptyTrashLocked()
}

func (s *CloudServer) collectLocked(user, hash string) {
	c := s.chunks[user][hash]
	if c == nil || c.refs > 0 || c.pins > 0 {
		return
	}
	delete(s.chunks[user], hash)
	s.trash = append(s.trash, trashedChunk{user: user, hash: hash, path: s.chunkPath(s.users[user].Subject, hash)})
}

// trashedChunk waits for the metadata that stopped referring to it to be saved, so that a crash
// in between leaves an orphan (removed at start-up) and never a file with missing content.
type trashedChunk struct{ user, hash, path string }

func (s *CloudServer) emptyTrashLocked() {
	for _, t := range s.trash {
		if s.chunks[t.user][t.hash] == nil {
			_ = os.Remove(t.path)
		}
	}
	s.trash = nil
}

func (s *CloudServer) refChunksLocked(user string, refs []ChunkRef) {
	m := s.chunks[user]
	if m == nil {
		m = make(map[string]*chunkInfo)
		s.chunks[user] = m
	}
	for _, r := range refs {
		c := m[r.H]
		if c == nil {
			c = &chunkInfo{size: r.N}
			m[r.H] = c
		}
		c.refs++
	}
}

func (s *CloudServer) unrefChunksLocked(user string, refs []ChunkRef) {
	for _, r := range refs {
		if c := s.chunks[user][r.H]; c != nil {
			c.refs--
			s.collectLocked(user, r.H)
		}
	}
}

// writeFileUnique is safe when two requests write the same path at once.
func writeFileUnique(path string, data []byte) error {
	if err := os.MkdirAll(filepath.Dir(path), 0700); err != nil {
		return err
	}
	f, err := os.CreateTemp(filepath.Dir(path), ".tmp-*")
	if err != nil {
		return err
	}
	_, err = f.Write(data)
	if err == nil {
		err = f.Sync()
	}
	if cerr := f.Close(); err == nil {
		err = cerr
	}
	if err == nil {
		err = os.Rename(f.Name(), path)
	}
	if err != nil {
		_ = os.Remove(f.Name())
	}
	return err
}

// rebuildChunks recounts references at start-up and removes files left by an interrupted upload.
func (s *CloudServer) rebuildChunks() error {
	s.chunks = make(map[string]map[string]*chunkInfo)
	for _, f := range s.files {
		s.refChunksLocked(f.Owner, f.Chunks)
	}
	for _, sn := range s.snapshots {
		if sn.Target == targetServer {
			s.refChunksLocked(sn.Owner, sn.allChunks())
		}
	}
	known := make(map[string]bool)
	for user, m := range s.chunks {
		for h := range m {
			known[s.chunkPath(s.users[user].Subject, h)] = true
		}
	}
	return filepath.WalkDir(s.objectsDir(), func(p string, d os.DirEntry, err error) error {
		if errors.Is(err, os.ErrNotExist) {
			return nil
		}
		if err != nil || d.IsDir() || known[p] {
			return err
		}
		return os.Remove(p)
	})
}

// chunkReader gives random access to a chunked file, decrypting one chunk at a time.
type chunkReader struct {
	s       *CloudServer
	subject string
	refs    []ChunkRef
	size    int64
	off     int64
	cur     int
	buf     []byte
}

func (s *CloudServer) newChunkReader(subject string, refs []ChunkRef, size int64) *chunkReader {
	return &chunkReader{s: s, subject: subject, refs: refs, size: size, cur: -1}
}

func (c *chunkReader) Seek(off int64, whence int) (int64, error) {
	switch whence {
	case io.SeekCurrent:
		off += c.off
	case io.SeekEnd:
		off += c.size
	}
	if off < 0 {
		return 0, errors.New("negative offset")
	}
	c.off = off
	return off, nil
}

func (c *chunkReader) Read(p []byte) (int, error) {
	if c.off >= c.size {
		return 0, io.EOF
	}
	i := int(c.off / chunkSize)
	if i >= len(c.refs) {
		return 0, io.ErrUnexpectedEOF
	}
	if i != c.cur {
		buf, err := c.s.readChunk(c.subject, c.refs[i])
		if err != nil {
			return 0, err
		}
		c.cur, c.buf = i, buf
	}
	at := c.off - int64(i)*chunkSize
	if at >= int64(len(c.buf)) {
		return 0, io.ErrUnexpectedEOF
	}
	n := copy(p, c.buf[at:])
	c.off += int64(n)
	return n, nil
}
