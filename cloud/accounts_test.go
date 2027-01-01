package main

import (
	"testing"
	"time"
)

func TestFamilyAndOrganizationAccounts(t *testing.T) {
	for _, kind := range []string{kindFamily, kindOrganization} {
		t.Run(kind, func(t *testing.T) { exerciseAccount(t, kind) })
	}
}

func exerciseAccount(t *testing.T, kind string) {
	c := startCloud(t)
	o, a, u, x := c.user("owner"), c.user("admin"), c.user("member"), c.user("stranger")
	o.want(400, "POST", "/api/v1/accounts", m{"kind": "gang", "name": "x"})
	id := o.want(201, "POST", "/api/v1/accounts", m{"kind": kind, "name": "Bayt"}).str("id")
	p := "/api/v1/accounts/" + id
	x.want(404, "GET", p, nil)
	x.want(404, "POST", p+"/invitations", m{"username": "stranger"})

	join := func(by, who *account, role string) {
		t.Helper()
		inv := by.want(201, "POST", p+"/invitations", m{"username": who.name, "role": role}).str("id")
		x.want(404, "POST", "/api/v1/invitations/"+inv+"/accept", nil)
		if l := who.want(200, "GET", "/api/v1/invitations", nil).list("invitations"); len(l) != 1 || l[0].str("account_name") != "Bayt" {
			t.Fatalf("invitations: %v", l)
		}
		who.want(200, "POST", "/api/v1/invitations/"+inv+"/accept", nil)
		who.want(404, "POST", "/api/v1/invitations/"+inv+"/accept", nil)
	}
	join(o, a, "admin")
	join(a, u, "member")
	a.want(403, "POST", p+"/invitations", m{"username": "stranger", "role": "admin"})
	u.want(403, "POST", p+"/invitations", m{"username": "stranger"})
	u.want(403, "DELETE", p+"/members/admin", nil)
	u.want(403, "PUT", p+"/members/member", m{"role": "owner"})
	a.want(403, "PUT", p+"/members/admin", m{"role": "owner"})
	a.want(409, "DELETE", p+"/members/owner", nil)
	u.want(403, "DELETE", p, nil)

	// Declined, expired and withdrawn invitations do not admit anyone.
	inv := o.want(201, "POST", p+"/invitations", m{"username": "stranger"}).str("id")
	x.want(200, "POST", "/api/v1/invitations/"+inv+"/decline", nil)
	x.want(404, "POST", "/api/v1/invitations/"+inv+"/accept", nil)
	inv = o.want(201, "POST", p+"/invitations", m{"username": "stranger"}).str("id")
	o.want(200, "DELETE", p+"/invitations/"+inv, nil)
	x.want(404, "POST", "/api/v1/invitations/"+inv+"/accept", nil)
	inv = o.want(201, "POST", p+"/invitations", m{"username": "stranger"}).str("id")
	c.clock.advance(inviteTTL + time.Second)
	for _, who := range []*account{o, a, u, x} { // the tokens expired as well
		who.token = c.anon().want(200, "POST", "/api/v1/auth/login", m{"username": who.name, "password": testPassword}).str("token")
	}
	x.want(404, "POST", "/api/v1/invitations/"+inv+"/accept", nil)

	// Files and documents shared with the account reach members only, and only while they are members.
	f := u.upload("shared.txt", []byte("for all")).str("id")
	x.want(404, "POST", "/api/v1/files/"+f+"/shares", m{"account_id": id})
	u.want(200, "POST", "/api/v1/files/"+f+"/shares", m{"account_id": id, "permission": "read"})
	d := o.want(201, "POST", "/api/v1/documents", m{"title": "budget", "content": "1"}).str("id")
	o.want(200, "POST", "/api/v1/documents/"+d+"/shares", m{"account_id": id, "permission": "write"})
	o.want(404, "POST", "/api/v1/documents/"+d+"/shares", m{"account_id": "a-unknown"})
	if string(a.download(f)) != "for all" {
		t.Fatal("member cannot read a shared file")
	}
	u.want(200, "PUT", "/api/v1/documents/"+d, m{"base_revision": 1, "content": "2"})
	x.want(404, "GET", "/api/v1/files/"+f, nil)
	x.want(404, "GET", "/api/v1/documents/"+d, nil)
	a.want(200, "DELETE", p+"/members/member", nil)
	u.want(404, "GET", p, nil)
	u.want(404, "GET", "/api/v1/documents/"+d, nil)
	a.want(404, "GET", "/api/v1/files/"+f, nil) // the former member's file left with them

	// Ownership moves; the old owner keeps only admin rights.
	o.want(200, "PUT", p+"/members/admin", m{"role": "owner"})
	o.want(403, "DELETE", p, nil)
	a.want(200, "DELETE", p+"/members/owner", nil)
	o.want(404, "GET", p, nil)
	a.want(200, "DELETE", p, nil)
	a.want(404, "GET", p, nil)
}
