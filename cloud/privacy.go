package main

import (
	"archive/zip"
	"bytes"
	"compress/gzip"
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"html"
	"io"
	"log"
	"net/http"
	"os"
	"path/filepath"
	"regexp"
	"strings"
)

func (s *CloudServer) privacyGet(w http.ResponseWriter, r *http.Request, user string) error {
	s.mu.RLock()
	p := s.users[user].privacy()
	s.mu.RUnlock()
	return s.reply(w, http.StatusOK, "Privacy settings", p)
}

// privacyPatch changes only the settings that are present in the request.
func (s *CloudServer) privacyPatch(w http.ResponseWriter, r *http.Request, user string) error {
	raw, err := io.ReadAll(r.Body)
	if err != nil {
		return err
	}
	var out PrivacySettings
	if err := s.update(func() error {
		rec := s.users[user]
		out = rec.privacy()
		dec := json.NewDecoder(bytes.NewReader(raw))
		dec.DisallowUnknownFields() // a misspelt privacy setting must not look accepted
		if err := dec.Decode(&out); err != nil {
			return fail(http.StatusBadRequest, "Unknown or malformed privacy setting")
		}
		for _, v := range []string{out.AllowMessagesFrom, out.AllowSharesFrom, out.AllowInvitesFrom} {
			if v != audienceEveryone && v != audienceAccounts && v != audienceNobody {
				return fail(http.StatusBadRequest, "An audience must be everyone, accounts or nobody")
			}
		}
		if out.MessageRetentionDays < 0 || out.MessageRetentionDays > 3650 {
			return fail(http.StatusBadRequest, "message_retention_days must be 0 to 3650")
		}
		p := out
		rec.Privacy = &p
		s.users[user] = rec
		s.auditLocked(user, "privacy_changed", strings.Join(strings.Fields(string(raw)), " "))
		return nil
	}, "users", "audit"); err != nil {
		return err
	}
	return s.reply(w, http.StatusOK, "Privacy settings saved", out)
}

func (s *CloudServer) auditGet(w http.ResponseWriter, r *http.Request, user string) error {
	s.mu.RLock()
	list := append([]AuditEvent{}, s.audit[user]...)
	s.mu.RUnlock()
	return s.reply(w, http.StatusOK, "Account activity", map[string]interface{}{"events": list})
}

// personalData gathers everything held about a user except file contents and credentials.
// Map keys become file names in the export.
func (s *CloudServer) personalDataLocked(user string) map[string]interface{} {
	rec := s.users[user]
	blocks := []StoredBlock{}
	for _, b := range s.Blocks {
		if b.Owner == user {
			blocks = append(blocks, b)
		}
	}
	msgs := []E2EMessage{}
	for _, m := range s.messages {
		if m.From == user || m.To == user {
			msgs = append(msgs, m)
		}
	}
	posts := []map[string]interface{}{}
	for _, c := range s.channels {
		for _, p := range c.Posts {
			if p.Author == user {
				posts = append(posts, map[string]interface{}{"channel": c.Name, "content": p.Content, "posted_at": p.PostedAt})
			}
		}
	}
	chats := []map[string]interface{}{}
	for _, id := range sortedKeys(s.chats) {
		c := s.chats[id]
		m, ok := c.Members[user]
		if !ok {
			continue
		}
		visible := []GroupMessage{}
		for _, g := range c.Messages {
			if g.ID > m.Since {
				visible = append(visible, g)
			}
		}
		chats = append(chats, map[string]interface{}{"id": c.ID, "name": c.Name, "role": m.Role, "messages": visible})
	}
	docs, shared := []*Document{}, []map[string]interface{}{}
	for _, id := range sortedKeys(s.docs) {
		if d := s.docs[id]; d.Owner == user {
			docs = append(docs, d)
		} else {
			for _, rev := range d.Revisions {
				if rev.Author == user {
					shared = append(shared, map[string]interface{}{"document": d.ID, "revision": rev.Revision, "title": rev.Title, "content": rev.Content, "at": rev.At})
				}
			}
		}
	}
	files, links := []fileView{}, []map[string]interface{}{}
	for _, id := range sortedKeys(s.files) {
		if s.files[id].Owner == user {
			files = append(files, s.fileViewLocked(s.files[id], user))
		}
	}
	for _, h := range sortedKeys(s.shareLinks) {
		if s.shareLinks[h].Owner == user {
			links = append(links, s.shareLinks[h].view())
		}
	}
	teams := []map[string]interface{}{}
	for _, id := range sortedKeys(s.teams) {
		if t := s.teams[id]; t.Members[user] != "" {
			teams = append(teams, t.view(user))
		}
	}
	backups := []map[string]interface{}{}
	for _, id := range sortedKeys(s.snapshots) {
		if s.snapshots[id].Owner == user {
			backups = append(backups, s.snapshots[id].view())
		}
	}
	apps := []map[string]interface{}{}
	for _, id := range sortedKeys(s.oidcClients) {
		if s.oidcClients[id].Owner == user {
			apps = append(apps, s.oidcClients[id].view())
		}
	}
	devs := []map[string]interface{}{}
	for _, d := range rec.Devices {
		devs = append(devs, d.view())
	}
	marks := []Bookmark{}
	if b := s.bookmarks[user]; b != nil {
		for _, id := range sortedKeys(b.Items) {
			if !b.Items[id].Deleted {
				marks = append(marks, b.Items[id])
			}
		}
	}
	return map[string]interface{}{
		"profile": ownProfile(rec), "privacy": rec.privacy(), "devices": devs, "sync": blocks, "documents": docs, "contributions": shared,
		"bookmarks": marks, "vault": s.vaults[user], "messages": msgs, "group_chats": chats, "channel_posts": posts, "message_keys": s.keyBundles[user],
		"files": files, "share_links": links, "accounts": teams, "backups": backups, "backup_schedule": s.schedules[user],
		"applications": apps, "application_grants": s.oidcGrants[user], "activity": append([]AuditEvent{}, s.audit[user]...),
	}
}

// bookmarksHTML writes the Netscape bookmark format that every browser can import.
func bookmarksHTML(marks []Bookmark) string {
	var b strings.Builder
	b.WriteString("<!DOCTYPE NETSCAPE-Bookmark-file-1>\n<META HTTP-EQUIV=\"Content-Type\" CONTENT=\"text/html; charset=UTF-8\">\n<TITLE>Bookmarks</TITLE>\n<H1>Bookmarks</H1>\n<DL><p>\n")
	for _, m := range marks {
		fmt.Fprintf(&b, "<DT><A HREF=\"%s\" ADD_DATE=\"%d\" TAGS=\"%s\">%s</A>\n", html.EscapeString(m.URL), m.UpdatedAt.Unix(), html.EscapeString(strings.Join(m.Tags, ",")), html.EscapeString(m.Title))
	}
	b.WriteString("</DL><p>\n")
	return b.String()
}

// privacyExport streams a zip with every record and file of the account.
func (s *CloudServer) privacyExport(w http.ResponseWriter, r *http.Request, user string) error {
	pins := s.newPins(user)
	defer pins.release()
	parts := map[string][]byte{}
	var files []FileRecord
	var subject string
	if err := func() error {
		s.mu.Lock()
		defer s.mu.Unlock()
		s.auditLocked(user, "data_exported", "")
		subject = s.users[user].Subject
		data := s.personalDataLocked(user)
		for name, v := range data {
			raw, err := json.MarshalIndent(v, "", "  ")
			if err != nil {
				return err
			}
			parts[name+".json"] = raw
		}
		parts["bookmarks.html"] = []byte(bookmarksHTML(data["bookmarks"].([]Bookmark)))
		for _, f := range s.files {
			if f.Owner == user {
				files = append(files, *f)
				for _, c := range f.Chunks {
					s.chunks[user][c.H].pins++
					pins.refs = append(pins.refs, c)
				}
			}
		}
		return s.saveLocked("audit")
	}(); err != nil {
		return err
	}
	w.Header().Set("Content-Type", "application/zip")
	w.Header().Set("Content-Disposition", `attachment; filename="halal-cloud-export.zip"`)
	w.Header().Set("Cache-Control", "no-store")
	if err := s.writeExport(w, parts, files, subject); err != nil {
		// The status line is gone; cutting the connection is the only honest signal left.
		log.Printf("export: %v", err)
		panic(http.ErrAbortHandler)
	}
	return nil
}

func (s *CloudServer) writeExport(w io.Writer, parts map[string][]byte, files []FileRecord, subject string) error {
	z := zip.NewWriter(w)
	for _, name := range sortedKeys(parts) {
		f, err := z.Create(name)
		if err != nil {
			return err
		}
		if _, err := f.Write(parts[name]); err != nil {
			return err
		}
	}
	for _, rec := range files {
		f, err := z.CreateHeader(&zip.FileHeader{Name: "files/" + rec.Path, Method: zip.Deflate, Modified: rec.ModifiedAt})
		if err != nil {
			return err
		}
		if _, err := io.Copy(f, s.newChunkReader(subject, rec.Chunks, rec.Size)); err != nil {
			return err
		}
	}
	return z.Close()
}

type dataCategory struct {
	Category string `json:"category"`
	Records  int    `json:"records"`
	Purpose  string `json:"purpose"`
	Readable bool   `json:"readable_by_server"`
	Keeping  string `json:"kept"`
}

// privacyInventory answers "what do you hold about me, why, and for how long".
func (s *CloudServer) privacyInventory(w http.ResponseWriter, r *http.Request, user string) error {
	var out []dataCategory
	var p PrivacySettings
	_ = s.view(func() error {
		d := s.personalDataLocked(user)
		p = s.users[user].privacy()
		msgKeep := "until you delete the account"
		if p.MessageRetentionDays > 0 {
			msgKeep = fmt.Sprintf("%d days", p.MessageRetentionDays)
		}
		vaultCount := 0
		if v := s.vaults[user]; v != nil {
			vaultCount = len(v.Versions)
		}
		out = []dataCategory{
			{"profile", 1, "identify the account", true, "until you delete the account"},
			{"devices", len(d["devices"].([]map[string]interface{})), "passwordless login", true, "until you remove the device"},
			{"sync", len(d["sync"].([]StoredBlock)), "synchronise your devices", !p.RequireEncryptedSync, "until you delete the account"},
			{"documents", len(d["documents"].([]*Document)), "write and share documents", true, fmt.Sprintf("until you delete them, last %d revisions", maxDocRevisions)},
			{"bookmarks", len(d["bookmarks"].([]Bookmark)), "synchronise your browsers", true, "until you delete them"},
			{"vault", vaultCount, "synchronise your password manager", false, fmt.Sprintf("last %d versions", maxVaultVersions)},
			{"messages", len(d["messages"].([]E2EMessage)), "deliver direct messages", false, msgKeep},
			{"group_chats", len(d["group_chats"].([]map[string]interface{})), "deliver group messages", false, msgKeep},
			{"channel_posts", len(d["channel_posts"].([]map[string]interface{})), "public community channels", true, "until you delete the account"},
			{"files", len(d["files"].([]fileView)), "store and share files (encrypted on disk with a server-held key)", true, "until you delete them"},
			{"backups", len(d["backups"].([]map[string]interface{})), "restore lost data", true, "until you delete them or your schedule's keep limit"},
			{"activity", len(d["activity"].([]AuditEvent)), "show you what happened in your account", true, fmt.Sprintf("last %d events", maxAuditEvents)},
		}
		return nil
	})
	return s.reply(w, http.StatusOK, "Data held about you", map[string]interface{}{
		"categories": out, "settings": p,
		"rights": map[string]string{"access": "GET /api/v1/privacy/export", "rectification": "PATCH /api/v1/profile",
			"restriction": "PATCH /api/v1/privacy/settings", "erasure": "POST /api/v1/privacy/delete-account"},
	})
}

// accountDelete erases the account. Copies on external targets go first: if one cannot be reached the
// account stays, rather than claiming an erasure that did not happen.
func (s *CloudServer) accountDelete(w http.ResponseWriter, r *http.Request, user string) error {
	var req struct {
		Password string `json:"password"`
		TOTPCode string `json:"totp_code"`
		Confirm  string `json:"confirm"`
	}
	if err := decodeBody(r, &req); err != nil {
		return err
	}
	if req.Confirm != user {
		return fail(http.StatusBadRequest, "confirm must repeat the username")
	}
	if err := s.confirmPassword(r, user, req.Password, req.TOTPCode); err != nil {
		return err
	}
	unlock, err := s.lockBackups(user)
	if err != nil {
		return err
	}
	defer unlock()
	s.mu.RLock()
	subject := s.users[user].Subject
	s.mu.RUnlock()
	ctx, cancel := context.WithTimeout(r.Context(), backupTimeout)
	defer cancel()
	if err := s.purgeTargets(ctx, user, subject); err != nil {
		return err
	}
	if err := s.purgeLedgerBackups(user, subject); err != nil {
		return err
	}
	if err := s.update(func() error {
		s.eraseLocked(user)
		return nil
	}, append(sortedKeys(s.stateFiles()), "users", "cloud_ledger", "messages", "channels")...); err != nil {
		return err
	}
	if err := os.RemoveAll(filepath.Join(s.objectsDir(), subject)); err != nil {
		return err
	}
	return s.reply(w, http.StatusOK, "The account and its data were deleted", nil)
}

func (s *CloudServer) purgeTargets(ctx context.Context, user, subject string) error {
	type place struct{ target, subject string }
	places := map[place]bool{}
	for name := range s.targets { // also catches leftovers of a backup that broke off
		places[place{name, subject}] = true
	}
	s.mu.RLock()
	for _, sn := range s.snapshots {
		if sn.Owner == user && sn.Target != targetServer {
			places[place{sn.Target, sn.Subject}] = true
		}
	}
	s.mu.RUnlock()
	for p := range places {
		ext, err := s.target(p.target)
		if err != nil {
			return err
		}
		keys, err := ext.List(ctx, p.subject+"/")
		if err != nil {
			return targetFailure(err)
		}
		for _, k := range keys {
			if err := ext.Delete(ctx, k); err != nil {
				return targetFailure(err)
			}
		}
	}
	return nil
}

// eraseLocked removes the user from every record. Shared spaces that others still use pass to another member.
func (s *CloudServer) eraseLocked(user string) {
	blocks := make([]StoredBlock, 0, len(s.Blocks))
	for _, b := range s.Blocks {
		if b.Owner != user {
			blocks = append(blocks, b)
		}
	}
	s.Blocks = blocks
	msgs := make([]E2EMessage, 0, len(s.messages))
	for _, m := range s.messages {
		if m.From != user && m.To != user {
			msgs = append(msgs, m)
		}
	}
	s.messages = msgs
	chans := make([]CommunityChannel, 0, len(s.channels))
	for _, c := range s.channels {
		posts := make([]ChannelPost, 0, len(c.Posts))
		for _, p := range c.Posts {
			if p.Author != user {
				posts = append(posts, p)
			}
		}
		if c.Posts = posts; c.CreatedBy == user {
			c.CreatedBy = deletedUserTag
		}
		chans = append(chans, c)
	}
	s.channels = chans
	for id, c := range s.chats {
		if _, ok := c.Members[user]; !ok {
			hasOld := false
			for _, m := range c.Messages {
				hasOld = hasOld || m.From == user
			}
			if !hasOld {
				continue
			}
		}
		n := c.clone()
		n.Messages = make([]GroupMessage, 0, len(c.Messages))
		for _, m := range c.Messages {
			if m.From != user {
				n.Messages = append(n.Messages, m)
			}
		}
		if m, ok := n.Members[user]; ok {
			roles := map[string]string{}
			for k, v := range n.Members {
				roles[k] = v.Role
			}
			next := successor(roles, user)
			delete(n.Members, user)
			n.KeyEpoch++
			if next == "" {
				delete(s.chats, id)
				continue
			}
			if m.Role == roleOwner {
				heir := n.Members[next]
				heir.Role = roleOwner
				n.Members[next] = heir
			}
		}
		s.chats[id] = n
	}
	for id, t := range s.teams {
		n := t.clone()
		n.Invites = nil
		for _, i := range t.Invites {
			if i.Username != user && i.InvitedBy != user {
				n.Invites = append(n.Invites, i)
			}
		}
		if role := n.Members[user]; role != "" {
			next := successor(n.Members, user)
			delete(n.Members, user)
			if next == "" {
				s.deleteTeamLocked(id)
				continue
			}
			if role == roleOwner {
				n.Members[next] = roleOwner
			}
		}
		s.teams[id] = n
	}
	for id, f := range s.files {
		if f.Owner == user {
			s.removeFileLocked(f)
		} else if _, ok := f.ACL.Users[user]; ok {
			c := *f
			c.ACL = f.ACL.without(user)
			s.files[id] = &c
		}
	}
	for id, d := range s.docs {
		if d.Owner == user {
			delete(s.docs, id)
			continue
		}
		c := *d
		c.ACL = d.ACL.without(user)
		c.Revisions = append([]DocRevision(nil), d.Revisions...)
		for i := range c.Revisions {
			if c.Revisions[i].Author == user {
				c.Revisions[i].Author = deletedUserTag
			}
		}
		s.docs[id] = &c
	}
	for id, sn := range s.snapshots {
		if sn.Owner == user {
			delete(s.snapshots, id)
		}
	}
	for id, c := range s.oidcClients {
		if c.Owner == user {
			s.deleteClientLocked(id)
		}
	}
	s.dropSessionsLocked(user)
	for _, c := range s.calls {
		if c.Invited[user] {
			s.leaveCallLocked(c, user)
		}
	}
	delete(s.fileChanges, user)
	delete(s.schedules, user)
	delete(s.keyBundles, user)
	delete(s.bookmarks, user)
	delete(s.vaults, user)
	delete(s.oidcGrants, user)
	delete(s.audit, user)
	delete(s.chunks, user) // the whole object directory is removed afterwards
	delete(s.peers, user)
	delete(s.signals, user)
	delete(s.users, user)
}

var oldLedgerBackup = regexp.MustCompile(`^bak-[0-9]+\.e2ee\.gz$`)

// purgeLedgerBackups deletes the account's own ledger backups, and takes its blocks out of backups written
// by older versions, which held every account's blocks in one file.
func (s *CloudServer) purgeLedgerBackups(user, subject string) error {
	dir := filepath.Join(s.dataDir, "backups")
	entries, err := os.ReadDir(dir)
	if err != nil {
		return err
	}
	for _, e := range entries {
		p := filepath.Join(dir, e.Name())
		if strings.HasPrefix(e.Name(), ledgerBackupPrefix(subject)) {
			if err := os.Remove(p); err != nil && !errors.Is(err, os.ErrNotExist) {
				return err
			}
			continue
		}
		if !oldLedgerBackup.MatchString(e.Name()) {
			continue
		}
		raw, err := os.ReadFile(p)
		if err != nil {
			return err
		}
		blocks, err := s.openLedgerBackup(raw)
		if err != nil {
			log.Printf("ledger backup %s cannot be read and was left alone: %v", e.Name(), err)
			continue
		}
		kept := []StoredBlock{}
		for _, b := range blocks {
			if b.Owner != user {
				kept = append(kept, b)
			}
		}
		if len(kept) == len(blocks) {
			continue
		}
		if raw, err = s.sealLedgerBackup(kept); err != nil {
			return err
		}
		if err := atomicWriteFile(p, raw, 0600); err != nil {
			return err
		}
	}
	return nil
}

func ledgerBackupPrefix(subject string) string { return "bak-" + subject + "-" }

func (s *CloudServer) sealLedgerBackup(blocks []StoredBlock) ([]byte, error) {
	plain, err := json.Marshal(blocks)
	if err != nil {
		return nil, err
	}
	var buf bytes.Buffer
	gw := gzip.NewWriter(&buf)
	if _, err := gw.Write(plain); err != nil {
		return nil, err
	}
	if err := gw.Close(); err != nil {
		return nil, err
	}
	return EncryptGCM(s.backupKey, buf.Bytes())
}

func (s *CloudServer) openLedgerBackup(encrypted []byte) ([]StoredBlock, error) {
	zipped, err := DecryptGCM(s.backupKey, encrypted)
	if err != nil {
		return nil, err
	}
	gr, err := gzip.NewReader(bytes.NewReader(zipped))
	if err != nil {
		return nil, err
	}
	defer gr.Close()
	plain, err := io.ReadAll(gr)
	if err != nil {
		return nil, err
	}
	var blocks []StoredBlock
	return blocks, json.Unmarshal(plain, &blocks)
}
