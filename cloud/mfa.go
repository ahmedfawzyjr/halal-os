package main

import (
	"crypto/hmac"
	"crypto/rand"
	"crypto/sha1"
	"crypto/subtle"
	"encoding/base32"
	"encoding/binary"
	"fmt"
	"strings"
	"time"
)

// GenerateTOTPSecret returns a random Base32-encoded 20-byte secret compatible with authenticator apps.
func GenerateTOTPSecret() (string, error) {
	buf := make([]byte, 20)
	if _, err := rand.Read(buf); err != nil {
		return "", err
	}
	return base32.StdEncoding.WithPadding(base32.NoPadding).EncodeToString(buf), nil
}

// GenerateTOTP computes an RFC 6238 6-digit HMAC-SHA1 TOTP code for the given Unix timestamp.
func GenerateTOTP(base32Secret string, unixTime int64) (string, error) {
	key, err := base32.StdEncoding.WithPadding(base32.NoPadding).DecodeString(strings.ToUpper(strings.TrimSpace(base32Secret)))
	if err != nil {
		return "", err
	}
	counter := uint64(unixTime / 30)
	var cb [8]byte
	binary.BigEndian.PutUint64(cb[:], counter)
	mac := hmac.New(sha1.New, key)
	mac.Write(cb[:])
	sum := mac.Sum(nil)
	off := sum[len(sum)-1] & 0x0F
	bin := (uint32(sum[off]&0x7F) << 24) | (uint32(sum[off+1]) << 16) | (uint32(sum[off+2]) << 8) | uint32(sum[off+3])
	return fmt.Sprintf("%06d", bin%1000000), nil
}

// VerifyTOTP checks a 6-digit TOTP code against a ±1 step window (90s total).
func VerifyTOTP(base32Secret, code string, now time.Time) bool {
	c := strings.TrimSpace(code)
	if len(c) != 6 {
		return false
	}
	ts := now.Unix()
	for _, delta := range []int64{-30, 0, 30} {
		expected, err := GenerateTOTP(base32Secret, ts+delta)
		if err != nil {
			return false
		}
		if subtle.ConstantTimeCompare([]byte(expected), []byte(c)) == 1 {
			return true
		}
	}
	return false
}
