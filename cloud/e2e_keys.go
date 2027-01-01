package main

import (
	"crypto/ecdh"
	"crypto/ed25519"
	"encoding/base64"
	"net/http"
	"time"
)

const maxOneTimeKeys = 200

// KeyBundle publishes the public keys others need to start an end-to-end encrypted conversation (X3DH style).
// The identity key signs the prekey, so the server cannot swap the prekey without detection by
// clients that have compared fingerprints.
type KeyBundle struct {
	IdentityKey  string    `json:"identity_key"`  // Ed25519
	SignedPreKey string    `json:"signed_prekey"` // X25519
	Signature    string    `json:"signature"`     // identity key over the raw prekey
	OneTimeKeys  []string  `json:"one_time_keys"` // X25519, each handed out once
	UpdatedAt    time.Time `json:"updated_at"`
}

func decodeX25519(v string) bool {
	raw, err := base64.StdEncoding.DecodeString(v)
	if err != nil {
		return false
	}
	_, err = ecdh.X25519().NewPublicKey(raw)
	return err == nil
}

func (s *CloudServer) keysPut(w http.ResponseWriter, r *http.Request, user string) error {
	var req KeyBundle
	if err := decodeBody(r, &req); err != nil {
		return err
	}
	id, err1 := base64.StdEncoding.DecodeString(req.IdentityKey)
	pre, err2 := base64.StdEncoding.DecodeString(req.SignedPreKey)
	sig, err3 := base64.StdEncoding.DecodeString(req.Signature)
	if err1 != nil || err2 != nil || err3 != nil || len(id) != ed25519.PublicKeySize || !decodeX25519(req.SignedPreKey) || !ed25519.Verify(id, pre, sig) {
		return fail(http.StatusUnprocessableEntity, "signed_prekey must be an X25519 key signed by identity_key")
	}
	if len(req.OneTimeKeys) > maxOneTimeKeys {
		return fail(http.StatusBadRequest, "At most %d one-time keys", maxOneTimeKeys)
	}
	for _, k := range req.OneTimeKeys {
		if !decodeX25519(k) {
			return fail(http.StatusUnprocessableEntity, "one_time_keys must be X25519 keys")
		}
	}
	req.UpdatedAt = s.nowFunc().UTC()
	if err := s.update(func() error {
		if old := s.keyBundles[user]; old != nil && old.IdentityKey != req.IdentityKey {
			s.auditLocked(user, "messaging_identity_changed", "")
		}
		s.keyBundles[user] = &req
		return nil
	}, "key_bundles", "audit"); err != nil {
		return err
	}
	return s.reply(w, http.StatusOK, "Keys published", map[string]int{"one_time_keys": len(req.OneTimeKeys)})
}

// keysClaim returns a user's public keys and uses up one of their one-time keys.
func (s *CloudServer) keysClaim(w http.ResponseWriter, r *http.Request, user string) error {
	name := r.PathValue("name")
	out := map[string]interface{}{}
	if err := s.limiter.take("keys:"+hashToken(user+"\x00"+name), 30); err != nil { // no draining of someone's one-time keys
		return err
	}
	if err := s.update(func() error {
		if err := s.contactAllowedLocked(user, name, messagesRule); err != nil {
			return err
		}
		b := s.keyBundles[name]
		if b == nil {
			return fail(http.StatusNotFound, "This user has not published keys")
		}
		out["username"], out["identity_key"], out["signed_prekey"], out["signature"] = name, b.IdentityKey, b.SignedPreKey, b.Signature
		if name != user && len(b.OneTimeKeys) > 0 {
			c := *b
			out["one_time_key"] = b.OneTimeKeys[0]
			c.OneTimeKeys = append([]string(nil), b.OneTimeKeys[1:]...)
			s.keyBundles[name] = &c
		}
		return nil
	}, "key_bundles"); err != nil {
		return err
	}
	return s.reply(w, http.StatusOK, "Public keys", out)
}
