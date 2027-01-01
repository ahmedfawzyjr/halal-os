package main

import (
	"crypto/ed25519"
	"crypto/rand"
	"encoding/hex"
	"errors"
	"fmt"
	"os"
	"path/filepath"
)

// loadOrCreateEd25519Key loads a persistent Ed25519 private key or creates a new one in dataDir.
func loadOrCreateEd25519Key(dataDir string) (ed25519.PublicKey, ed25519.PrivateKey, error) {
	if err := os.MkdirAll(dataDir, 0700); err != nil {
		return nil, nil, err
	}
	keyPath := filepath.Join(dataDir, "ed25519_root.key")
	if raw, err := os.ReadFile(keyPath); err == nil {
		decoded, err := hex.DecodeString(string(raw))
		if err == nil && len(decoded) == ed25519.PrivateKeySize {
			priv := ed25519.PrivateKey(decoded)
			pub := priv.Public().(ed25519.PublicKey)
			return pub, priv, nil
		}
	}
	pub, priv, err := ed25519.GenerateKey(rand.Reader)
	if err != nil {
		return nil, nil, err
	}
	if err := os.WriteFile(keyPath, []byte(hex.EncodeToString(priv)), 0600); err != nil {
		return nil, nil, err
	}
	return pub, priv, nil
}

func isValidSHA256Hex(h string) bool {
	if len(h) != 64 {
		return false
	}
	_, err := hex.DecodeString(h)
	return err == nil
}

func canonicalAppBytes(app AppItem) []byte {
	return []byte(fmt.Sprintf("%s|%s|%s|%s|%s|%s|%s|%s", app.ID, app.Slug, app.Version, app.Hash, app.FaithSafety, app.Source.Type, app.Source.Package, app.Origin))
}

func signApp(priv ed25519.PrivateKey, app AppItem) string {
	sig := ed25519.Sign(priv, canonicalAppBytes(app))
	return hex.EncodeToString(sig)
}

func verifyEd25519Hex(pub ed25519.PublicKey, message []byte, sigHex string) error {
	if len(pub) != ed25519.PublicKeySize {
		return errors.New("invalid ed25519 public key size")
	}
	sig, err := hex.DecodeString(sigHex)
	if err != nil || len(sig) != ed25519.SignatureSize {
		return errors.New("invalid ed25519 signature hex")
	}
	if !ed25519.Verify(pub, message, sig) {
		return errors.New("ed25519 signature verification failed")
	}
	return nil
}
