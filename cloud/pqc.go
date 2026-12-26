package main

import (
	"crypto/rand"
	"crypto/sha256"
	"crypto/subtle"
	"encoding/binary"
	"encoding/hex"
	"fmt"
	"strings"
)

const (
	wotsW    = 16
	wotsLen1 = 64
	wotsLen2 = 3
	wotsLen  = wotsLen1 + wotsLen2 // 67 chains
)

// WotsKeypair represents a Winternitz One-Time Signature (w=16, SHA-256) keypair.
type WotsKeypair struct {
	Algorithm    string `json:"algorithm"`
	SeedHex      string `json:"seed_hex"`
	PublicKeyHex string `json:"public_key_hex"`
}

// WotsSignature holds the 67 32-byte chain elements for a SHA-256 WOTS+ signature.
type WotsSignature struct {
	Algorithm      string   `json:"algorithm"`
	MsgSHA256      string   `json:"msg_sha256"`
	ChainValuesHex []string `json:"chain_values_hex"`
}

func wotsDeriveSK(seed []byte, idx int) [32]byte {
	h := sha256.New()
	h.Write([]byte("WOTS-SK:"))
	h.Write(seed)
	var b [4]byte
	binary.BigEndian.PutUint32(b[:], uint32(idx))
	h.Write(b[:])
	var out [32]byte
	copy(out[:], h.Sum(nil))
	return out
}

func wotsChain(in [32]byte, steps int) [32]byte {
	cur := in
	for i := 0; i < steps; i++ {
		cur = sha256.Sum256(cur[:])
	}
	return cur
}

func wotsDigits(msg []byte) [wotsLen]byte {
	digest := sha256.Sum256(msg)
	var digits [wotsLen]byte
	var csum uint32
	for i := 0; i < 32; i++ {
		hi := (digest[i] >> 4) & 0x0F
		lo := digest[i] & 0x0F
		digits[i*2] = hi
		digits[i*2+1] = lo
		csum += uint32(wotsW-1) - uint32(hi)
		csum += uint32(wotsW-1) - uint32(lo)
	}
	digits[64] = byte((csum >> 8) & 0x0F)
	digits[65] = byte((csum >> 4) & 0x0F)
	digits[66] = byte(csum & 0x0F)
	return digits
}

// GenerateWotsKeypair creates a fresh random 256-bit WOTS+ seed and corresponding public key hash.
func GenerateWotsKeypair() (WotsKeypair, error) {
	seed := make([]byte, 32)
	if _, err := rand.Read(seed); err != nil {
		return WotsKeypair{}, err
	}
	pkH := sha256.New()
	for i := 0; i < wotsLen; i++ {
		sk := wotsDeriveSK(seed, i)
		pk := wotsChain(sk, wotsW-1)
		pkH.Write(pk[:])
	}
	return WotsKeypair{
		Algorithm:    "WOTS+-SHA256-w16",
		SeedHex:      hex.EncodeToString(seed),
		PublicKeyHex: hex.EncodeToString(pkH.Sum(nil)),
	}, nil
}

// SignWots signs msg using the WOTS+ seed hex string.
func SignWots(seedHex string, msg []byte) (WotsSignature, error) {
	seed, err := hex.DecodeString(strings.TrimSpace(seedHex))
	if err != nil || len(seed) != 32 {
		return WotsSignature{}, fmt.Errorf("invalid WOTS+ seed: must be 32 bytes hex")
	}
	digits := wotsDigits(msg)
	vals := make([]string, wotsLen)
	for i := 0; i < wotsLen; i++ {
		sk := wotsDeriveSK(seed, i)
		elem := wotsChain(sk, int(digits[i]))
		vals[i] = hex.EncodeToString(elem[:])
	}
	sum := sha256.Sum256(msg)
	return WotsSignature{
		Algorithm:      "WOTS+-SHA256-w16",
		MsgSHA256:      hex.EncodeToString(sum[:]),
		ChainValuesHex: vals,
	}, nil
}

// VerifyWots verifies a WOTS+ signature against publicKeyHex and msg in constant time.
func VerifyWots(publicKeyHex string, msg []byte, sig WotsSignature) (bool, error) {
	if len(sig.ChainValuesHex) != wotsLen {
		return false, fmt.Errorf("expected %d chain elements, got %d", wotsLen, len(sig.ChainValuesHex))
	}
	digits := wotsDigits(msg)
	pkH := sha256.New()
	for i := 0; i < wotsLen; i++ {
		raw, err := hex.DecodeString(strings.TrimSpace(sig.ChainValuesHex[i]))
		if err != nil || len(raw) != 32 {
			return false, fmt.Errorf("invalid WOTS+ element at index %d", i)
		}
		var arr [32]byte
		copy(arr[:], raw)
		tip := wotsChain(arr, (wotsW-1)-int(digits[i]))
		pkH.Write(tip[:])
	}
	computed := hex.EncodeToString(pkH.Sum(nil))
	expected := strings.ToLower(strings.TrimSpace(publicKeyHex))
	if len(computed) != len(expected) {
		return false, nil
	}
	return subtle.ConstantTimeCompare([]byte(computed), []byte(expected)) == 1, nil
}
