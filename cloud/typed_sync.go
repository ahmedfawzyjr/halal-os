package main

import (
	"encoding/base64"
	"encoding/json"
	"net/http"
	"net/url"
	"strconv"
	"time"
	"unicode/utf8"
)

const (
	maxBookmarks     = 20000
	maxVaultBytes    = 10 << 20
	maxVaultVersions = 10
)

func parsePathInt(r *http.Request, name string) (int64, error) {
	n, err := strconv.ParseInt(r.PathValue(name), 10, 64)
	if err != nil || n < 0 {
		return 0, fail(http.StatusBadRequest, "%s must be a number", name)
	}
	return n, nil
}

// Bookmark is one synchronised bookmark. Version is the set revision at which it last changed.
type Bookmark struct {
	ID        string    `json:"id"`
	URL       string    `json:"url,omitempty"`
	Title     string    `json:"title,omitempty"`
	Folder    string    `json:"folder,omitempty"`
	Tags      []string  `json:"tags,omitempty"`
	Deleted   bool      `json:"deleted,omitempty"`
	Version   int64     `json:"version"`
	UpdatedAt time.Time `json:"updated_at"`
}

// BookmarkSet is all bookmarks of one account, including tombstones so that deletions reach other devices.
type BookmarkSet struct {
	Revision int64               `json:"revision"`
	Items    map[string]Bookmark `json:"items"`
}

func (b Bookmark) check() error {
	if b.ID == "" || len(b.ID) > 128 || len(b.Title) > 1000 || len(b.Folder) > 500 || len(b.Tags) > 50 {
		return fail(http.StatusBadRequest, "Bookmark needs an id, and a title, folder and tags of reasonable length")
	}
	for _, t := range b.Tags {
		if len(t) > 100 {
			return fail(http.StatusBadRequest, "Bookmark tag is too long")
		}
	}
	if b.Deleted {
		return nil
	}
	u, err := url.Parse(b.URL)
	if err != nil || len(b.URL) > 8192 || (u.Scheme != "http" && u.Scheme != "https") || u.Host == "" {
		return fail(http.StatusBadRequest, "Bookmark %q needs an http or https url", b.ID)
	}
	return nil
}

func (s *CloudServer) bookmarksGet(w http.ResponseWriter, r *http.Request, user string) error {
	since, err := queryInt(r, "since")
	if err != nil {
		return err
	}
	out, rev := []Bookmark{}, int64(0)
	if err := s.poll(r, func() bool {
		out = out[:0]
		set := s.bookmarks[user]
		if set == nil {
			return false
		}
		rev = set.Revision
		for _, id := range sortedKeys(set.Items) {
			if b := set.Items[id]; b.Version > since && !(since == 0 && b.Deleted) {
				out = append(out, b)
			}
		}
		return len(out) > 0
	}); err != nil {
		return err
	}
	return s.reply(w, http.StatusOK, "Bookmarks", map[string]interface{}{"revision": rev, "bookmarks": out})
}

// bookmarksSync applies changes one by one. A change made against an older version of the same bookmark
// is not applied; the stored bookmark comes back under "conflicts" instead.
func (s *CloudServer) bookmarksSync(w http.ResponseWriter, r *http.Request, user string) error {
	var req struct {
		Changes []struct {
			Bookmark
			BaseVersion int64 `json:"base_version"`
		} `json:"changes"`
	}
	if err := decodeBody(r, &req); err != nil {
		return err
	}
	var size int64
	for _, c := range req.Changes {
		if err := c.check(); err != nil {
			return err
		}
		size += int64(len(c.URL) + len(c.Title) + len(c.Folder))
	}
	applied, conflicts, rev := []Bookmark{}, []Bookmark{}, int64(0)
	if err := s.update(func() error {
		if err := s.reserveLocked(user, size); err != nil {
			return err
		}
		set := &BookmarkSet{Items: map[string]Bookmark{}}
		if old := s.bookmarks[user]; old != nil {
			set.Revision = old.Revision
			for k, v := range old.Items {
				set.Items[k] = v
			}
		}
		for _, c := range req.Changes {
			if cur := set.Items[c.ID]; cur.Version != c.BaseVersion {
				conflicts = append(conflicts, cur)
				continue
			}
			set.Revision++
			b := c.Bookmark
			if b.Deleted {
				b = Bookmark{ID: b.ID, Deleted: true}
			}
			b.Version, b.UpdatedAt = set.Revision, s.nowFunc().UTC()
			set.Items[b.ID] = b
			applied = append(applied, b)
		}
		if len(set.Items) > maxBookmarks {
			return fail(http.StatusRequestEntityTooLarge, "At most %d bookmarks are supported", maxBookmarks)
		}
		s.bookmarks[user] = set
		rev = set.Revision
		return nil
	}, "bookmarks"); err != nil {
		return err
	}
	return s.reply(w, http.StatusOK, "Bookmarks synchronised", map[string]interface{}{"revision": rev, "applied": applied, "conflicts": conflicts})
}

// VaultVersion is a password vault as the client encrypted it. KDF holds the client's public
// key-derivation parameters (salt, cost); the server never sees the passphrase or the key.
type VaultVersion struct {
	Version int             `json:"version"`
	Blob    string          `json:"blob"`
	KDF     json.RawMessage `json:"kdf,omitempty"`
	At      time.Time       `json:"at"`
}

type Vault struct {
	Versions []VaultVersion `json:"versions"`
}

func (v *Vault) head() int {
	if v == nil || len(v.Versions) == 0 {
		return 0
	}
	return v.Versions[len(v.Versions)-1].Version
}

// looksEncrypted catches clients that upload readable data by mistake: random bytes of this length
// are practically never valid UTF-8. It cannot prove that the encryption is any good.
func looksEncrypted(b64 string) bool {
	raw, err := base64.StdEncoding.DecodeString(b64)
	return err == nil && len(raw) >= 28 && !utf8.Valid(raw)
}

func (s *CloudServer) vaultGet(w http.ResponseWriter, r *http.Request, user string) error {
	return s.vaultReply(w, user, func(v *Vault) int64 { return int64(v.head()) })
}

func (s *CloudServer) vaultGetVersion(w http.ResponseWriter, r *http.Request, user string) error {
	n, err := parsePathInt(r, "version")
	if err != nil {
		return err
	}
	return s.vaultReply(w, user, func(*Vault) int64 { return n })
}

func (s *CloudServer) vaultReply(w http.ResponseWriter, user string, pick func(*Vault) int64) error {
	var out *VaultVersion
	_ = s.view(func() error {
		if v := s.vaults[user]; v != nil {
			for i := range v.Versions {
				if int64(v.Versions[i].Version) == pick(v) {
					c := v.Versions[i]
					out = &c
				}
			}
		}
		return nil
	})
	if out == nil {
		return fail(http.StatusNotFound, "No vault stored")
	}
	return s.reply(w, http.StatusOK, "Encrypted vault", out)
}

func (s *CloudServer) vaultVersions(w http.ResponseWriter, r *http.Request, user string) error {
	out := []map[string]interface{}{}
	_ = s.view(func() error {
		if v := s.vaults[user]; v != nil {
			for _, x := range v.Versions {
				out = append(out, map[string]interface{}{"version": x.Version, "at": x.At, "bytes": len(x.Blob)})
			}
		}
		return nil
	})
	return s.reply(w, http.StatusOK, "Vault versions", map[string]interface{}{"versions": out})
}

func (s *CloudServer) vaultPut(w http.ResponseWriter, r *http.Request, user string) error {
	var req struct {
		BaseVersion int             `json:"base_version"`
		Blob        string          `json:"blob"`
		KDF         json.RawMessage `json:"kdf"`
	}
	if err := decodeBody(r, &req); err != nil {
		return err
	}
	if len(req.Blob) > base64.StdEncoding.EncodedLen(maxVaultBytes) || len(req.KDF) > 4096 {
		return fail(http.StatusRequestEntityTooLarge, "Vault is too large")
	}
	if !looksEncrypted(req.Blob) {
		return fail(http.StatusUnprocessableEntity, "blob must be base64 of data that the client encrypted")
	}
	version := 0
	if err := s.update(func() error {
		old := s.vaults[user]
		if req.BaseVersion != old.head() {
			return failData(http.StatusConflict, map[string]int{"version": old.head()}, "The vault has a newer version")
		}
		if err := s.reserveLocked(user, int64(len(req.Blob))); err != nil {
			return err
		}
		version = s.putVaultLocked(user, req.Blob, req.KDF)
		return nil
	}, "vaults"); err != nil {
		return err
	}
	return s.reply(w, http.StatusOK, "Vault stored", map[string]int{"version": version})
}

func (s *CloudServer) putVaultLocked(user, blob string, kdf json.RawMessage) int {
	old := s.vaults[user]
	next := &Vault{}
	if old != nil {
		keep := old.Versions
		if len(keep) >= maxVaultVersions {
			keep = keep[len(keep)-maxVaultVersions+1:]
		}
		next.Versions = append(next.Versions, keep...)
	}
	v := old.head() + 1
	next.Versions = append(next.Versions, VaultVersion{Version: v, Blob: blob, KDF: kdf, At: s.nowFunc().UTC()})
	s.vaults[user] = next
	return v
}

// vaultDelete forgets every stored version.
func (s *CloudServer) vaultDelete(w http.ResponseWriter, r *http.Request, user string) error {
	if err := s.update(func() error {
		delete(s.vaults, user)
		return nil
	}, "vaults"); err != nil {
		return err
	}
	return s.reply(w, http.StatusOK, "Vault deleted", nil)
}
