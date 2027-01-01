package main

import (
	"crypto/hmac"
	"crypto/rand"
	"crypto/sha256"
	"crypto/subtle"
	"encoding/base64"
	"encoding/binary"
	"encoding/hex"
	"encoding/json"
	"errors"
	"fmt"
	"strings"
	"time"
)

const (
	pbkdf2Iterations = 100000
	pbkdf2SaltLen    = 16
	pbkdf2KeyLen     = 32
	jwtTTL           = 24 * time.Hour
)

// pbkdf2SHA256 implements RFC 2898 PBKDF2 with HMAC-SHA256 using only the Go standard library.
func pbkdf2SHA256(password, salt []byte, iter, keyLen int) []byte {
	hashLen := sha256.Size
	numBlocks := (keyLen + hashLen - 1) / hashLen
	dk := make([]byte, 0, numBlocks*hashLen)
	var blockBuf [4]byte

	for block := 1; block <= numBlocks; block++ {
		mac := hmac.New(sha256.New, password)
		mac.Write(salt)
		binary.BigEndian.PutUint32(blockBuf[:], uint32(block))
		mac.Write(blockBuf[:])
		u := mac.Sum(nil)
		t := make([]byte, len(u))
		copy(t, u)

		for i := 2; i <= iter; i++ {
			mac.Reset()
			mac.Write(u)
			u = mac.Sum(nil)
			for j := range t {
				t[j] ^= u[j]
			}
		}
		dk = append(dk, t...)
	}
	return dk[:keyLen]
}

// HashPassword generates a salted PBKDF2-HMAC-SHA256 password hash.
func HashPassword(password string) (saltHex, hashHex string, iterations int, err error) {
	salt := make([]byte, pbkdf2SaltLen)
	if _, err = rand.Read(salt); err != nil {
		return "", "", 0, err
	}
	dk := pbkdf2SHA256([]byte(password), salt, pbkdf2Iterations, pbkdf2KeyLen)
	return hex.EncodeToString(salt), hex.EncodeToString(dk), pbkdf2Iterations, nil
}

// VerifyPassword compares a plaintext password against a stored PBKDF2-HMAC-SHA256 hash in constant time.
func VerifyPassword(password, saltHex, hashHex string, iterations int) bool {
	if iterations <= 0 || password == "" {
		return false
	}
	salt, err := hex.DecodeString(saltHex)
	if err != nil {
		return false
	}
	expected, err := hex.DecodeString(hashHex)
	if err != nil {
		return false
	}
	actual := pbkdf2SHA256([]byte(password), salt, iterations, len(expected))
	return subtle.ConstantTimeCompare(actual, expected) == 1
}

type jwtHeader struct {
	Alg string `json:"alg"`
	Typ string `json:"typ"`
}

// JWTClaims represents verified claims in a Halal Cloud HS256 JWT.
type JWTClaims struct {
	Sub string `json:"sub"`
	JTI string `json:"jti"`
	IAT int64  `json:"iat"`
	EXP int64  `json:"exp"`
	// Epoch ties the token to the account's current credentials; see UserRecord.TokenEpoch.
	Epoch string `json:"epoch,omitempty"`
}

// SignJWT creates an HS256-signed JSON Web Token.
func SignJWT(secret []byte, username string, now time.Time) (string, JWTClaims, error) {
	return signSession(secret, username, "", now)
}

func signSession(secret []byte, username, epoch string, now time.Time) (string, JWTClaims, error) {
	if len(secret) < 16 {
		return "", JWTClaims{}, errors.New("jwt secret must be at least 16 bytes")
	}
	jtiBytes := make([]byte, 16)
	if _, err := rand.Read(jtiBytes); err != nil {
		return "", JWTClaims{}, err
	}
	claims := JWTClaims{
		Sub: username,
		JTI: hex.EncodeToString(jtiBytes),
		IAT: now.Unix(),
		EXP: now.Add(jwtTTL).Unix(),

		Epoch: epoch,
	}
	headerJSON, err := json.Marshal(jwtHeader{Alg: "HS256", Typ: "JWT"})
	if err != nil {
		return "", JWTClaims{}, err
	}
	claimsJSON, err := json.Marshal(claims)
	if err != nil {
		return "", JWTClaims{}, err
	}
	hEnc := base64.RawURLEncoding.EncodeToString(headerJSON)
	cEnc := base64.RawURLEncoding.EncodeToString(claimsJSON)
	signingInput := hEnc + "." + cEnc

	mac := hmac.New(sha256.New, secret)
	mac.Write([]byte(signingInput))
	sigEnc := base64.RawURLEncoding.EncodeToString(mac.Sum(nil))
	return signingInput + "." + sigEnc, claims, nil
}

// VerifyJWT strictly validates HS256 algorithm, HMAC signature, and expiration timestamp.
func VerifyJWT(secret []byte, token string, now time.Time) (JWTClaims, error) {
	parts := strings.Split(token, ".")
	if len(parts) != 3 {
		return JWTClaims{}, errors.New("malformed jwt")
	}
	headerBytes, err := base64.RawURLEncoding.DecodeString(parts[0])
	if err != nil {
		return JWTClaims{}, errors.New("invalid jwt header encoding")
	}
	var hdr jwtHeader
	if err := json.Unmarshal(headerBytes, &hdr); err != nil || hdr.Alg != "HS256" || hdr.Typ != "JWT" {
		return JWTClaims{}, errors.New("unsupported jwt algorithm or type")
	}

	signingInput := parts[0] + "." + parts[1]
	mac := hmac.New(sha256.New, secret)
	mac.Write([]byte(signingInput))
	expectedSig := mac.Sum(nil)

	actualSig, err := base64.RawURLEncoding.DecodeString(parts[2])
	if err != nil {
		return JWTClaims{}, errors.New("invalid jwt signature encoding")
	}
	if subtle.ConstantTimeCompare(actualSig, expectedSig) != 1 {
		return JWTClaims{}, errors.New("invalid jwt signature")
	}

	claimsBytes, err := base64.RawURLEncoding.DecodeString(parts[1])
	if err != nil {
		return JWTClaims{}, errors.New("invalid jwt payload encoding")
	}
	var claims JWTClaims
	if err := json.Unmarshal(claimsBytes, &claims); err != nil {
		return JWTClaims{}, errors.New("invalid jwt claims")
	}
	if claims.Sub == "" || claims.JTI == "" {
		return JWTClaims{}, errors.New("missing required jwt claims")
	}
	if now.Unix() >= claims.EXP {
		return JWTClaims{}, fmt.Errorf("jwt expired at %d", claims.EXP)
	}
	return claims, nil
}
