package main

import (
	"net/http"
	"sort"
	"time"
)

const (
	sharePrefix     = "/api/v1/share/"
	maxLinkLifetime = 365 * 24 * time.Hour
	defaultLinkLife = 7 * 24 * time.Hour
)

// ShareLink opens one file to whoever holds the token. Only the token's hash is stored.
type ShareLink struct {
	ID        string    `json:"id"`
	FileID    string    `json:"file_id"`
	Owner     string    `json:"owner"`
	ExpiresAt time.Time `json:"expires_at"`
	CreatedAt time.Time `json:"created_at"`
	PassSalt  string    `json:"pass_salt,omitempty"`
	PassHash  string    `json:"pass_hash,omitempty"`
	PassIter  int       `json:"pass_iter,omitempty"`
}

func (l *ShareLink) view() map[string]interface{} {
	return map[string]interface{}{"id": l.ID, "file_id": l.FileID, "expires_at": l.ExpiresAt, "created_at": l.CreatedAt, "has_password": l.PassHash != ""}
}

func (s *CloudServer) fileShare(w http.ResponseWriter, r *http.Request, user string) error {
	var req shareRequest
	if err := decodeBody(r, &req); err != nil {
		return err
	}
	return s.changeFileACL(w, r, user, func(acl ACL) (ACL, error) { return s.grantLocked(user, acl, req) })
}

func (s *CloudServer) fileUnshare(w http.ResponseWriter, r *http.Request, user string) error {
	q := r.URL.Query()
	return s.changeFileACL(w, r, user, func(acl ACL) (ACL, error) {
		return acl.revoke(q.Get("username"), q.Get("account_id")), nil
	})
}

func (s *CloudServer) changeFileACL(w http.ResponseWriter, r *http.Request, user string, change func(ACL) (ACL, error)) error {
	var v fileView
	if err := s.update(func() error {
		f, err := s.fileForLocked(r.PathValue("id"), user, permOwner)
		if err != nil {
			return err
		}
		acl, err := change(f.ACL)
		if err != nil {
			return err
		}
		c := *f
		c.ACL = acl
		s.files[f.ID] = &c
		s.auditLocked(user, "file_sharing_changed", f.ID)
		v = s.fileViewLocked(&c, user)
		return nil
	}, "files", "audit"); err != nil {
		return err
	}
	return s.reply(w, http.StatusOK, "Sharing updated", v)
}

func (s *CloudServer) linkCreate(w http.ResponseWriter, r *http.Request, user string) error {
	var req struct {
		ExpiresIn int64  `json:"expires_in"`
		Password  string `json:"password"`
	}
	if err := decodeBody(r, &req); err != nil {
		return err
	}
	if req.ExpiresIn == 0 {
		req.ExpiresIn = int64(defaultLinkLife / time.Second)
	}
	now := s.nowFunc()
	exp, err := parseExpiry(now, req.ExpiresIn, maxLinkLifetime)
	if err != nil {
		return err
	}
	id, err := randomID("l-")
	if err != nil {
		return err
	}
	token, err := randomToken()
	if err != nil {
		return err
	}
	l := &ShareLink{ID: id, FileID: r.PathValue("id"), Owner: user, ExpiresAt: exp, CreatedAt: now.UTC()}
	if req.Password != "" {
		if l.PassSalt, l.PassHash, l.PassIter, err = HashPassword(req.Password); err != nil {
			return err
		}
	}
	if err := s.update(func() error {
		if _, err := s.fileForLocked(l.FileID, user, permOwner); err != nil {
			return err
		}
		s.shareLinks[hashToken(token)] = l
		s.auditLocked(user, "share_link_created", l.ID)
		return nil
	}, "share_links", "audit"); err != nil {
		return err
	}
	data := l.view()
	data["token"], data["path"] = token, sharePrefix+token
	return s.reply(w, http.StatusCreated, "Share link created; the token is shown only once", data)
}

func (s *CloudServer) linkList(w http.ResponseWriter, r *http.Request, user string) error {
	out := []map[string]interface{}{}
	if err := s.view(func() error {
		if _, err := s.fileForLocked(r.PathValue("id"), user, permOwner); err != nil {
			return err
		}
		for _, l := range s.shareLinks {
			if l.FileID == r.PathValue("id") {
				out = append(out, l.view())
			}
		}
		return nil
	}); err != nil {
		return err
	}
	sort.Slice(out, func(i, j int) bool { return out[i]["id"].(string) < out[j]["id"].(string) })
	return s.reply(w, http.StatusOK, "Share links", map[string]interface{}{"links": out})
}

func (s *CloudServer) linkRevoke(w http.ResponseWriter, r *http.Request, user string) error {
	if err := s.update(func() error {
		for h, l := range s.shareLinks {
			if l.ID == r.PathValue("link") && l.FileID == r.PathValue("id") && l.Owner == user {
				delete(s.shareLinks, h)
				s.auditLocked(user, "share_link_revoked", l.ID)
				return nil
			}
		}
		return fail(http.StatusNotFound, "Share link not found")
	}, "share_links", "audit"); err != nil {
		return err
	}
	return s.reply(w, http.StatusOK, "Share link revoked", nil)
}

// linkOpen serves a file to anyone holding a live token, plus the password when one is set.
func (s *CloudServer) linkOpen(w http.ResponseWriter, r *http.Request) error {
	var link ShareLink
	var f FileRecord
	if err := s.view(func() error {
		l := s.shareLinks[hashToken(r.PathValue("token"))]
		if l == nil || !s.nowFunc().Before(l.ExpiresAt) || s.files[l.FileID] == nil {
			return fail(http.StatusNotFound, "This link does not exist or has expired")
		}
		link, f = *l, *s.files[l.FileID]
		return nil
	}); err != nil {
		return err
	}
	w.Header().Set("Referrer-Policy", "no-referrer")
	if link.PassHash != "" {
		pw := r.Header.Get("X-Share-Password")
		if pw == "" {
			return fail(http.StatusUnauthorized, "This link needs a password in the X-Share-Password header")
		}
		ok, err := s.guard(r, "share", link.ID)
		if err != nil {
			return err
		}
		if !VerifyPassword(pw, link.PassSalt, link.PassHash, link.PassIter) {
			return fail(http.StatusUnauthorized, "Wrong link password")
		}
		ok()
	}
	return s.serveFile(w, r, f)
}
