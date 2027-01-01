package main

import (
	"net/http"
	"sort"
	"strings"
	"time"
)

const (
	kindFamily       = "family"
	kindOrganization = "organization"
	roleOwner        = "owner"
	roleAdmin        = "admin"
	roleMember       = "member"
	inviteTTL        = 7 * 24 * time.Hour
	maxTeamMembers   = 1000
)

// Team is a family or organization account: an owner, members with roles, and pending invitations.
// Files and documents can be shared with the account as a whole.
type Team struct {
	ID        string            `json:"id"`
	Kind      string            `json:"kind"`
	Name      string            `json:"name"`
	Members   map[string]string `json:"members"` // username -> role
	Invites   []TeamInvite      `json:"invites"`
	CreatedAt time.Time         `json:"created_at"`
}

type TeamInvite struct {
	ID        string    `json:"id"`
	Username  string    `json:"username"`
	Role      string    `json:"role"`
	InvitedBy string    `json:"invited_by"`
	ExpiresAt time.Time `json:"expires_at"`
}

// clone gives the writer its own copy, because readers may still hold the stored one.
func (t *Team) clone() *Team {
	c := *t
	c.Members = make(map[string]string, len(t.Members))
	for k, v := range t.Members {
		c.Members[k] = v
	}
	c.Invites = append([]TeamInvite(nil), t.Invites...)
	return &c
}

func (t *Team) manages(user string) bool {
	return t.Members[user] == roleOwner || t.Members[user] == roleAdmin
}

func (t *Team) view(user string) map[string]interface{} {
	members := []map[string]string{}
	for _, m := range sortedKeys(t.Members) {
		members = append(members, map[string]string{"username": m, "role": t.Members[m]})
	}
	v := map[string]interface{}{"id": t.ID, "kind": t.Kind, "name": t.Name, "role": t.Members[user], "members": members, "created_at": t.CreatedAt}
	if t.manages(user) {
		v["invitations"] = t.Invites
	}
	return v
}

func (s *CloudServer) teamForLocked(id, user string) (*Team, error) {
	t := s.teams[id]
	if t == nil || t.Members[user] == "" {
		return nil, fail(http.StatusNotFound, "Account not found")
	}
	return t, nil
}

// changeTeam runs one modification on a copy of the account and stores the result.
func (s *CloudServer) changeTeam(r *http.Request, user string, fn func(t *Team) error) (*Team, error) {
	var out *Team
	err := s.update(func() error {
		t, err := s.teamForLocked(r.PathValue("id"), user)
		if err != nil {
			return err
		}
		out = t.clone()
		if err := fn(out); err != nil {
			return err
		}
		s.teams[t.ID] = out
		return nil
	}, "accounts")
	return out, err
}

func (s *CloudServer) teamCreate(w http.ResponseWriter, r *http.Request, user string) error {
	var req struct {
		Kind string `json:"kind"`
		Name string `json:"name"`
	}
	if err := decodeBody(r, &req); err != nil {
		return err
	}
	if req.Kind != kindFamily && req.Kind != kindOrganization {
		return fail(http.StatusBadRequest, "kind must be family or organization")
	}
	if req.Name = strings.TrimSpace(req.Name); req.Name == "" || !plainText(req.Name, 100) {
		return fail(http.StatusBadRequest, "name is required")
	}
	id, err := randomID("a-")
	if err != nil {
		return err
	}
	t := &Team{ID: id, Kind: req.Kind, Name: req.Name, Members: map[string]string{user: roleOwner}, CreatedAt: s.nowFunc().UTC()}
	if err := s.update(func() error { s.teams[id] = t; return nil }, "accounts"); err != nil {
		return err
	}
	return s.reply(w, http.StatusCreated, "Account created", t.view(user))
}

func (s *CloudServer) teamList(w http.ResponseWriter, r *http.Request, user string) error {
	out := []map[string]interface{}{}
	_ = s.view(func() error {
		for _, id := range sortedKeys(s.teams) {
			if s.teams[id].Members[user] != "" {
				out = append(out, s.teams[id].view(user))
			}
		}
		return nil
	})
	return s.reply(w, http.StatusOK, "Accounts", map[string]interface{}{"accounts": out})
}

func (s *CloudServer) teamGet(w http.ResponseWriter, r *http.Request, user string) error {
	s.mu.RLock()
	t, err := s.teamForLocked(r.PathValue("id"), user)
	s.mu.RUnlock()
	if err != nil {
		return err
	}
	return s.reply(w, http.StatusOK, "Account", t.view(user))
}

func (s *CloudServer) teamDelete(w http.ResponseWriter, r *http.Request, user string) error {
	if err := s.update(func() error {
		t, err := s.teamForLocked(r.PathValue("id"), user)
		if err != nil {
			return err
		}
		if t.Members[user] != roleOwner {
			return fail(http.StatusForbidden, "Only the owner can delete the account")
		}
		s.deleteTeamLocked(t.ID)
		return nil
	}, "accounts", "files", "documents"); err != nil {
		return err
	}
	return s.reply(w, http.StatusOK, "Account deleted", nil)
}

// deleteTeamLocked also withdraws everything that was shared with the account.
func (s *CloudServer) deleteTeamLocked(id string) {
	delete(s.teams, id)
	for fid, f := range s.files {
		if f.ACL.Accounts[id] != "" {
			c := *f
			c.ACL = f.ACL.revoke("", id)
			s.files[fid] = &c
		}
	}
	for did, d := range s.docs {
		if d.ACL.Accounts[id] != "" {
			c := *d
			c.ACL = d.ACL.revoke("", id)
			s.docs[did] = &c
		}
	}
}

func (s *CloudServer) teamInvite(w http.ResponseWriter, r *http.Request, user string) error {
	var req struct {
		Username string `json:"username"`
		Role     string `json:"role"`
	}
	if err := decodeBody(r, &req); err != nil {
		return err
	}
	if req.Role == "" {
		req.Role = roleMember
	}
	id, err := randomID("i-")
	if err != nil {
		return err
	}
	inv := TeamInvite{ID: id, Username: req.Username, Role: req.Role, InvitedBy: user, ExpiresAt: s.nowFunc().Add(inviteTTL).UTC()}
	if _, err := s.changeTeam(r, user, func(t *Team) error {
		if !t.manages(user) {
			return fail(http.StatusForbidden, "Only the owner and admins can invite")
		}
		if req.Role != roleMember && !(req.Role == roleAdmin && t.Members[user] == roleOwner) {
			return fail(http.StatusForbidden, "role must be member, or admin when the owner invites")
		}
		if t.Members[req.Username] != "" {
			return fail(http.StatusConflict, "Already a member")
		}
		if len(t.Members)+len(t.Invites) >= maxTeamMembers {
			return fail(http.StatusConflict, "The account is full")
		}
		if err := s.contactAllowedLocked(user, req.Username, func(p PrivacySettings) string { return p.AllowInvitesFrom }); err != nil {
			return err
		}
		kept := []TeamInvite{}
		for _, i := range t.Invites {
			if i.Username != req.Username && s.nowFunc().Before(i.ExpiresAt) {
				kept = append(kept, i)
			}
		}
		t.Invites = append(kept, inv)
		return nil
	}); err != nil {
		return err
	}
	return s.reply(w, http.StatusCreated, "Invitation sent", inv)
}

func (s *CloudServer) inviteList(w http.ResponseWriter, r *http.Request, user string) error {
	out := []map[string]interface{}{}
	_ = s.view(func() error {
		for _, t := range s.teams {
			for _, i := range t.Invites {
				if i.Username == user && s.nowFunc().Before(i.ExpiresAt) {
					out = append(out, map[string]interface{}{"id": i.ID, "account_id": t.ID, "account_name": t.Name, "kind": t.Kind, "role": i.Role, "invited_by": i.InvitedBy, "expires_at": i.ExpiresAt})
				}
			}
		}
		return nil
	})
	sort.Slice(out, func(i, j int) bool { return out[i]["id"].(string) < out[j]["id"].(string) })
	return s.reply(w, http.StatusOK, "Invitations", map[string]interface{}{"invitations": out})
}

// inviteAnswer accepts or declines an invitation addressed to the caller.
func (s *CloudServer) inviteAnswer(accept bool) userHandler {
	return func(w http.ResponseWriter, r *http.Request, user string) error {
		var out map[string]interface{}
		if err := s.update(func() error {
			for id, t := range s.teams {
				for n, i := range t.Invites {
					if i.ID != r.PathValue("id") || i.Username != user || !s.nowFunc().Before(i.ExpiresAt) {
						continue
					}
					c := t.clone()
					c.Invites = append(c.Invites[:n], c.Invites[n+1:]...)
					if accept {
						c.Members[user] = i.Role
						out = c.view(user)
					}
					s.teams[id] = c
					return nil
				}
			}
			return fail(http.StatusNotFound, "Invitation not found or expired")
		}, "accounts"); err != nil {
			return err
		}
		if accept {
			return s.reply(w, http.StatusOK, "You joined the account", out)
		}
		return s.reply(w, http.StatusOK, "Invitation declined", nil)
	}
}

// inviteCancel lets the owner or an admin withdraw an invitation.
func (s *CloudServer) inviteCancel(w http.ResponseWriter, r *http.Request, user string) error {
	if _, err := s.changeTeam(r, user, func(t *Team) error {
		if !t.manages(user) {
			return fail(http.StatusForbidden, "Only the owner and admins can do that")
		}
		for n, i := range t.Invites {
			if i.ID == r.PathValue("invite") {
				t.Invites = append(t.Invites[:n], t.Invites[n+1:]...)
				return nil
			}
		}
		return fail(http.StatusNotFound, "Invitation not found")
	}); err != nil {
		return err
	}
	return s.reply(w, http.StatusOK, "Invitation withdrawn", nil)
}

// memberRole changes a member's role. Giving away "owner" transfers the account.
func (s *CloudServer) memberRole(w http.ResponseWriter, r *http.Request, user string) error {
	var req struct {
		Role string `json:"role"`
	}
	if err := decodeBody(r, &req); err != nil {
		return err
	}
	name := r.PathValue("name")
	t, err := s.changeTeam(r, user, func(t *Team) error {
		if t.Members[user] != roleOwner {
			return fail(http.StatusForbidden, "Only the owner can change roles")
		}
		if t.Members[name] == "" {
			return fail(http.StatusNotFound, "Member not found")
		}
		if name == user {
			return fail(http.StatusConflict, "Transfer ownership to someone else instead")
		}
		switch req.Role {
		case roleAdmin, roleMember:
		case roleOwner:
			t.Members[user] = roleAdmin
		default:
			return fail(http.StatusBadRequest, "role must be owner, admin or member")
		}
		t.Members[name] = req.Role
		return nil
	})
	if err != nil {
		return err
	}
	return s.reply(w, http.StatusOK, "Role changed", t.view(user))
}

// memberRemove removes a member, or lets a member leave.
func (s *CloudServer) memberRemove(w http.ResponseWriter, r *http.Request, user string) error {
	name := r.PathValue("name")
	if _, err := s.changeTeam(r, user, func(t *Team) error {
		target := t.Members[name]
		switch {
		case name != user && !t.manages(user):
			return fail(http.StatusForbidden, "Only the owner and admins can remove members")
		case target == "":
			return fail(http.StatusNotFound, "Member not found")
		case target == roleOwner:
			return fail(http.StatusConflict, "The owner must transfer or delete the account")
		case name != user && target == roleAdmin && t.Members[user] != roleOwner:
			return fail(http.StatusForbidden, "Only the owner can remove an admin")
		}
		delete(t.Members, name)
		return nil
	}); err != nil {
		return err
	}
	return s.reply(w, http.StatusOK, "Member removed", nil)
}

// successor picks who takes over when an owner's account is deleted: an admin, else a member.
func successor(members map[string]string, leaving string) string {
	best := ""
	for _, m := range sortedKeys(members) {
		if m == leaving {
			continue
		}
		if members[m] == roleAdmin {
			return m
		}
		if best == "" {
			best = m
		}
	}
	return best
}
