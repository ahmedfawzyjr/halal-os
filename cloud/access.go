package main

import (
	"net/http"
	"time"
)

const (
	permNone  = ""
	permRead  = "read"
	permWrite = "write"
	permOwner = "owner"
)

// ACL lists who besides the owner may use an item: named users and whole family or organization accounts.
type ACL struct {
	Users    map[string]string `json:"users,omitempty"`
	Accounts map[string]string `json:"accounts,omitempty"`
}

// permLocked returns what user may do with owner's item. Sharing with an account lasts while the owner belongs to it.
func (s *CloudServer) permLocked(owner string, acl ACL, user string) string {
	if owner == user {
		return permOwner
	}
	best := acl.Users[user]
	for id, p := range acl.Accounts {
		if t := s.teams[id]; t != nil && t.Members[owner] != "" && t.Members[user] != "" && (best == permNone || p == permWrite) {
			best = p
		}
	}
	return best
}

// without returns a copy of the ACL with one user removed.
func (a ACL) without(user string) ACL {
	out := ACL{Users: map[string]string{}, Accounts: map[string]string{}}
	for k, v := range a.Users {
		if k != user {
			out.Users[k] = v
		}
	}
	for k, v := range a.Accounts {
		out.Accounts[k] = v
	}
	return out
}

type shareRequest struct {
	Username   string `json:"username"`
	AccountID  string `json:"account_id"`
	Permission string `json:"permission"`
}

// grantLocked validates a share request by owner and returns the new ACL.
func (s *CloudServer) grantLocked(owner string, acl ACL, req shareRequest) (ACL, error) {
	if req.Permission == "" {
		req.Permission = permRead
	}
	if req.Permission != permRead && req.Permission != permWrite {
		return acl, fail(http.StatusBadRequest, "permission must be read or write")
	}
	if (req.Username == "") == (req.AccountID == "") {
		return acl, fail(http.StatusBadRequest, "give either username or account_id")
	}
	out := acl.without("")
	if req.AccountID != "" {
		t := s.teams[req.AccountID]
		if t == nil || t.Members[owner] == "" {
			return acl, fail(http.StatusNotFound, "Account not found")
		}
		out.Accounts[req.AccountID] = req.Permission
		return out, nil
	}
	if req.Username == owner {
		return acl, fail(http.StatusBadRequest, "You already own this item")
	}
	if err := s.contactAllowedLocked(owner, req.Username, func(p PrivacySettings) string { return p.AllowSharesFrom }); err != nil {
		return acl, err
	}
	out.Users[req.Username] = req.Permission
	return out, nil
}

func (a ACL) revoke(username, accountID string) ACL {
	out := a.without(username)
	delete(out.Accounts, accountID)
	return out
}

// contactAllowedLocked enforces the recipient's privacy choice about who may reach them.
func (s *CloudServer) contactAllowedLocked(from, to string, rule func(PrivacySettings) string) error {
	rec, ok := s.users[to]
	if !ok {
		return fail(http.StatusNotFound, "User not found")
	}
	if from == to {
		return nil
	}
	switch rule(rec.privacy()) {
	case audienceEveryone:
		return nil
	case audienceAccounts:
		if s.shareAccountLocked(from, to) {
			return nil
		}
	}
	return fail(http.StatusForbidden, "This user does not accept that from you")
}

func (s *CloudServer) shareAccountLocked(a, b string) bool {
	for _, t := range s.teams {
		if t.Members[a] != "" && t.Members[b] != "" {
			return true
		}
	}
	return false
}

func parseExpiry(now time.Time, seconds int64, max time.Duration) (time.Time, error) {
	if seconds < 0 || seconds > int64(max/time.Second) {
		return time.Time{}, fail(http.StatusBadRequest, "expires_in must be between 1 and %d seconds", int64(max/time.Second))
	}
	return now.Add(time.Duration(seconds) * time.Second).UTC(), nil
}
