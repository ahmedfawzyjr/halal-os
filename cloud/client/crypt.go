package client

import (
	"bufio"
	"crypto/aes"
	"crypto/cipher"
	"crypto/hmac"
	"crypto/rand"
	"crypto/sha256"
	"encoding/binary"
	"encoding/hex"
	"errors"
	"io"
)

const (
	passphraseRounds = 600000
	segmentSize      = 64 << 10
	streamMagic      = "HALE2E1\n"
)

// Keys are derived from the user's passphrase and never leave the device.
type Keys struct{ content, names []byte }

// DeriveKeys turns a passphrase into keys. Every device of the same user gets the same ones.
func DeriveKeys(user, passphrase string) (Keys, error) {
	if len(passphrase) < 10 {
		return Keys{}, errors.New("the encryption passphrase needs at least 10 characters")
	}
	salt := sha256.Sum256([]byte("halal-sync-v1\x00" + user))
	root := pbkdf2([]byte(passphrase), salt[:], passphraseRounds)
	return Keys{content: prf(root, "content"), names: prf(root, "names")}, nil
}

func prf(key []byte, label string) []byte {
	m := hmac.New(sha256.New, key)
	m.Write([]byte(label))
	return m.Sum(nil)
}

// pbkdf2 is RFC 8018 PBKDF2-HMAC-SHA256 for a single 32-byte block.
func pbkdf2(password, salt []byte, rounds int) []byte {
	m := hmac.New(sha256.New, password)
	m.Write(salt)
	m.Write([]byte{0, 0, 0, 1})
	u := m.Sum(nil)
	out := append([]byte(nil), u...)
	for i := 1; i < rounds; i++ {
		m.Reset()
		m.Write(u)
		u = m.Sum(u[:0])
		for j := range out {
			out[j] ^= u[j]
		}
	}
	return out
}

// remoteName hides a path from the server while giving every device the same name for it.
func (k Keys) remoteName(rel string) string { return "e2e/" + hex.EncodeToString(prf(k.names, rel)) }

// fileCipher uses a fresh key per file version, so segment counters can serve as nonces. The remote name is
// bound into the key: content the server moves to another name does not decrypt.
func (k Keys) fileCipher(salt []byte, name string) (cipher.AEAD, error) {
	b, err := aes.NewCipher(prf(k.content, string(salt)+name))
	if err != nil {
		return nil, err
	}
	return cipher.NewGCM(b)
}

func segmentNonce(i uint64, last bool) []byte {
	n := make([]byte, 12)
	binary.BigEndian.PutUint64(n[3:11], i)
	if last {
		n[11] = 1
	}
	return n
}

// encrypt writes r as authenticated segments. The last one is marked, so truncation is detected.
func (k Keys) encrypt(w io.Writer, r io.Reader, name string) error {
	salt := make([]byte, 32)
	if _, err := rand.Read(salt); err != nil {
		return err
	}
	gcm, err := k.fileCipher(salt, name)
	if err != nil {
		return err
	}
	if _, err := w.Write(append([]byte(streamMagic), salt...)); err != nil {
		return err
	}
	in, buf := bufio.NewReaderSize(r, segmentSize), make([]byte, segmentSize)
	for i := uint64(0); ; i++ {
		n, err := io.ReadFull(in, buf)
		if err != nil && !errors.Is(err, io.EOF) && !errors.Is(err, io.ErrUnexpectedEOF) {
			return err
		}
		_, peek := in.Peek(1)
		last := errors.Is(peek, io.EOF)
		if _, err := w.Write(gcm.Seal(nil, segmentNonce(i, last), buf[:n], nil)); err != nil {
			return err
		}
		if last {
			return nil
		}
		if peek != nil {
			return peek
		}
	}
}

// decrypt writes only verified content; on error the caller must discard what it got so far.
func (k Keys) decrypt(w io.Writer, r io.Reader, name string) error {
	head := make([]byte, len(streamMagic)+32)
	if _, err := io.ReadFull(r, head); err != nil || string(head[:len(streamMagic)]) != streamMagic {
		return errors.New("not an encrypted file of this client")
	}
	gcm, err := k.fileCipher(head[len(streamMagic):], name)
	if err != nil {
		return err
	}
	in, buf := bufio.NewReaderSize(r, segmentSize), make([]byte, segmentSize+gcm.Overhead())
	for i := uint64(0); ; i++ {
		n, err := io.ReadFull(in, buf)
		if err != nil && !errors.Is(err, io.ErrUnexpectedEOF) && !errors.Is(err, io.EOF) {
			return err
		}
		_, peek := in.Peek(1)
		last := errors.Is(peek, io.EOF)
		if !last && peek != nil {
			return peek
		}
		plain, err := gcm.Open(nil, segmentNonce(i, last), buf[:n], nil)
		if err != nil {
			return errors.New("wrong passphrase, or the file was damaged or altered")
		}
		if _, err := w.Write(plain); err != nil {
			return err
		}
		if last {
			return nil
		}
	}
}
