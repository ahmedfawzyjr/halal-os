package main

import (
	"net/http"
	"sort"
	"strings"
	"time"
	"unicode/utf8"
)

const (
	maxDocBytes     = 2 << 20
	maxDocRevisions = 200
)

// DocRevision is one saved state of a document.
type DocRevision struct {
	Revision int       `json:"revision"`
	Title    string    `json:"title"`
	Content  string    `json:"content"`
	Author   string    `json:"author"`
	At       time.Time `json:"at"`
}

// Document is a shared text document. Writers must name the revision they started from.
type Document struct {
	ID        string        `json:"id"`
	Owner     string        `json:"owner"`
	ACL       ACL           `json:"acl"`
	CreatedAt time.Time     `json:"created_at"`
	Revisions []DocRevision `json:"revisions"`
}

func (d *Document) head() DocRevision { return d.Revisions[len(d.Revisions)-1] }

func (d *Document) at(rev int64) *DocRevision {
	for i := range d.Revisions {
		if int64(d.Revisions[i].Revision) == rev {
			return &d.Revisions[i]
		}
	}
	return nil
}

func (s *CloudServer) docViewLocked(d *Document, user string) map[string]interface{} {
	h := d.head()
	perm := s.permLocked(d.Owner, d.ACL, user)
	v := map[string]interface{}{"id": d.ID, "owner": d.Owner, "title": h.Title, "content": h.Content, "revision": h.Revision,
		"updated_by": h.Author, "updated_at": h.At, "created_at": d.CreatedAt, "permission": perm}
	if perm == permOwner {
		v["shared_with"] = d.ACL
	}
	return v
}

func (s *CloudServer) docForLocked(id, user string, perms ...string) (*Document, error) {
	d := s.docs[id]
	if d == nil {
		return nil, fail(http.StatusNotFound, "Document not found")
	}
	got := s.permLocked(d.Owner, d.ACL, user)
	if got == permNone {
		return nil, fail(http.StatusNotFound, "Document not found")
	}
	for _, p := range perms {
		if p == got {
			return d, nil
		}
	}
	if len(perms) > 0 {
		return nil, fail(http.StatusForbidden, "You do not have permission to do that")
	}
	return d, nil
}

func checkDoc(title, content string) error {
	if strings.TrimSpace(title) == "" || len(title) > 300 {
		return fail(http.StatusBadRequest, "title must be 1 to 300 bytes")
	}
	if len(content) > maxDocBytes {
		return fail(http.StatusRequestEntityTooLarge, "Document is larger than %d bytes", maxDocBytes)
	}
	return nil
}

func (s *CloudServer) docCreate(w http.ResponseWriter, r *http.Request, user string) error {
	var req struct {
		Title   string `json:"title"`
		Content string `json:"content"`
	}
	if err := decodeBody(r, &req); err != nil {
		return err
	}
	if err := checkDoc(req.Title, req.Content); err != nil {
		return err
	}
	id, err := randomID("d-")
	if err != nil {
		return err
	}
	var v map[string]interface{}
	if err := s.update(func() error {
		if err := s.reserveLocked(user, int64(len(req.Content))); err != nil {
			return err
		}
		now := s.nowFunc().UTC()
		d := &Document{ID: id, Owner: user, CreatedAt: now, Revisions: []DocRevision{{Revision: 1, Title: req.Title, Content: req.Content, Author: user, At: now}}}
		s.docs[id] = d
		v = s.docViewLocked(d, user)
		return nil
	}, "documents"); err != nil {
		return err
	}
	return s.reply(w, http.StatusCreated, "Document created", v)
}

func (s *CloudServer) docList(w http.ResponseWriter, r *http.Request, user string) error {
	out := []map[string]interface{}{}
	_ = s.view(func() error {
		for _, d := range s.docs {
			if s.permLocked(d.Owner, d.ACL, user) != permNone {
				v := s.docViewLocked(d, user)
				delete(v, "content")
				out = append(out, v)
			}
		}
		return nil
	})
	sort.Slice(out, func(i, j int) bool { return out[i]["id"].(string) < out[j]["id"].(string) })
	return s.reply(w, http.StatusOK, "Documents", map[string]interface{}{"documents": out})
}

// docGet returns the newest revision. With after=N&wait=S it waits for a revision newer than N.
func (s *CloudServer) docGet(w http.ResponseWriter, r *http.Request, user string) error {
	after, err := queryInt(r, "after")
	if err != nil {
		return err
	}
	var v map[string]interface{}
	var docErr error
	if err := s.poll(r, func() bool {
		d, err := s.docForLocked(r.PathValue("id"), user)
		if docErr = err; err != nil {
			return true
		}
		v = s.docViewLocked(d, user)
		return int64(d.head().Revision) > after
	}); err != nil {
		return err
	}
	if docErr != nil {
		return docErr
	}
	return s.reply(w, http.StatusOK, "Document", v)
}

// docEdit replaces a run of characters. Positions count Unicode code points in the base revision,
// and every edit of one request refers to that same base.
type docEdit struct {
	At     int    `json:"at"`
	Delete int    `json:"delete"`
	Insert string `json:"insert"`
}

func applyEdits(content string, edits []docEdit) (string, error) {
	text := []rune(content)
	sorted := append([]docEdit(nil), edits...)
	sort.SliceStable(sorted, func(i, j int) bool { return sorted[i].At < sorted[j].At })
	var out strings.Builder
	pos := 0
	for _, e := range sorted {
		if e.At < pos || e.Delete < 0 || e.At > len(text) || e.Delete > len(text)-e.At {
			return "", fail(http.StatusBadRequest, "Edits overlap or fall outside the document")
		}
		out.WriteString(string(text[pos:e.At]))
		out.WriteString(e.Insert)
		pos = e.At + e.Delete
	}
	out.WriteString(string(text[pos:]))
	return out.String(), nil
}

// docUpdate saves a new revision from full content or a list of edits, or answers 409 with the current state.
func (s *CloudServer) docUpdate(w http.ResponseWriter, r *http.Request, user string) error {
	var req struct {
		BaseRevision int       `json:"base_revision"`
		Title        *string   `json:"title"`
		Content      *string   `json:"content"`
		Edits        []docEdit `json:"edits"`
	}
	if err := decodeBody(r, &req); err != nil {
		return err
	}
	if req.Content != nil && req.Edits != nil {
		return fail(http.StatusBadRequest, "Send either content or edits")
	}
	var v map[string]interface{}
	if err := s.update(func() error {
		d, err := s.docForLocked(r.PathValue("id"), user, permOwner, permWrite)
		if err != nil {
			return err
		}
		h := d.head()
		if req.BaseRevision != h.Revision {
			return failData(http.StatusConflict, s.docViewLocked(d, user), "The document has a newer revision")
		}
		title, content := h.Title, h.Content
		if req.Title != nil {
			title = *req.Title
		}
		if req.Content != nil {
			content = *req.Content
		} else if content, err = applyEdits(content, req.Edits); err != nil {
			return err
		}
		if !utf8.ValidString(content) {
			return fail(http.StatusBadRequest, "content must be text")
		}
		if err := checkDoc(title, content); err != nil {
			return err
		}
		if err := s.reserveLocked(d.Owner, int64(len(content))); err != nil {
			return err
		}
		v = s.docViewLocked(s.appendRevisionLocked(d, title, content, user), user)
		return nil
	}, "documents"); err != nil {
		return err
	}
	return s.reply(w, http.StatusOK, "Document saved", v)
}

func (s *CloudServer) appendRevisionLocked(d *Document, title, content, author string) *Document {
	c := *d
	revs := d.Revisions
	if len(revs) >= maxDocRevisions {
		revs = revs[len(revs)-maxDocRevisions+1:]
	}
	c.Revisions = append(append([]DocRevision(nil), revs...),
		DocRevision{Revision: d.head().Revision + 1, Title: title, Content: content, Author: author, At: s.nowFunc().UTC()})
	s.docs[d.ID] = &c
	return &c
}

func (s *CloudServer) docHistory(w http.ResponseWriter, r *http.Request, user string) error {
	out := []map[string]interface{}{}
	if err := s.view(func() error {
		d, err := s.docForLocked(r.PathValue("id"), user)
		if err != nil {
			return err
		}
		for _, rev := range d.Revisions {
			out = append(out, map[string]interface{}{"revision": rev.Revision, "title": rev.Title, "author": rev.Author, "at": rev.At, "bytes": len(rev.Content)})
		}
		return nil
	}); err != nil {
		return err
	}
	return s.reply(w, http.StatusOK, "Revision history", map[string]interface{}{"revisions": out})
}

func (s *CloudServer) docRevision(w http.ResponseWriter, r *http.Request, user string) error {
	n, err := parsePathInt(r, "rev")
	if err != nil {
		return err
	}
	var rev DocRevision
	if err := s.view(func() error {
		d, err := s.docForLocked(r.PathValue("id"), user)
		if err != nil {
			return err
		}
		found := d.at(n)
		if found == nil {
			return fail(http.StatusNotFound, "Revision not found")
		}
		rev = *found
		return nil
	}); err != nil {
		return err
	}
	return s.reply(w, http.StatusOK, "Revision", rev)
}

func (s *CloudServer) docShare(w http.ResponseWriter, r *http.Request, user string) error {
	var req shareRequest
	if err := decodeBody(r, &req); err != nil {
		return err
	}
	return s.changeDocACL(w, r, user, func(acl ACL) (ACL, error) { return s.grantLocked(user, acl, req) })
}

func (s *CloudServer) docUnshare(w http.ResponseWriter, r *http.Request, user string) error {
	q := r.URL.Query()
	return s.changeDocACL(w, r, user, func(acl ACL) (ACL, error) {
		return acl.revoke(q.Get("username"), q.Get("account_id")), nil
	})
}

func (s *CloudServer) changeDocACL(w http.ResponseWriter, r *http.Request, user string, change func(ACL) (ACL, error)) error {
	var v map[string]interface{}
	if err := s.update(func() error {
		d, err := s.docForLocked(r.PathValue("id"), user, permOwner)
		if err != nil {
			return err
		}
		acl, err := change(d.ACL)
		if err != nil {
			return err
		}
		c := *d
		c.ACL = acl
		s.docs[d.ID] = &c
		s.auditLocked(user, "document_sharing_changed", d.ID)
		v = s.docViewLocked(&c, user)
		return nil
	}, "documents", "audit"); err != nil {
		return err
	}
	return s.reply(w, http.StatusOK, "Sharing updated", v)
}

func (s *CloudServer) docDelete(w http.ResponseWriter, r *http.Request, user string) error {
	if err := s.update(func() error {
		d, err := s.docForLocked(r.PathValue("id"), user, permOwner)
		if err != nil {
			return err
		}
		delete(s.docs, d.ID)
		return nil
	}, "documents"); err != nil {
		return err
	}
	return s.reply(w, http.StatusOK, "Document deleted", nil)
}
