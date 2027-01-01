package client

import (
	"bytes"
	"crypto/aes"
	"crypto/cipher"
	"crypto/ecdh"
	"crypto/ed25519"
	"crypto/rand"
	"crypto/sha256"
	"encoding/base64"
	"encoding/hex"
	"encoding/json"
	"errors"
	"fmt"
	"net/http"
	"os"
	"path/filepath"
	"time"
)

const (
	envelopeVersion = 1
	oneTimeKeyCount = 50
)

// Identity holds this device's private messaging keys and the identities it has met. It is stored only locally.
type Identity struct {
	Sign    []byte            `json:"sign"`     // Ed25519 seed
	PreKey  []byte            `json:"prekey"`   // X25519
	OneTime map[string][]byte `json:"one_time"` // public -> private, deleted after use
	Peers   map[string]string `json:"peers"`    // username -> identity key seen first
	path    string
}

// Message is a decrypted message.
type Message struct {
	ID     int
	From   string
	Text   string
	SentAt time.Time
	Err    error // why a message could not be opened
}

type envelope struct {
	V         int    `json:"v"`
	Identity  []byte `json:"id"`
	Ephemeral []byte `json:"eph"`
	OneTime   []byte `json:"otk,omitempty"`
	Nonce     []byte `json:"n"`
	Box       []byte `json:"box"`
	Signature []byte `json:"sig"`
}

// OpenIdentity loads the identity file or creates one.
func OpenIdentity(path string) (*Identity, error) {
	id := &Identity{path: path}
	raw, err := os.ReadFile(path)
	if errors.Is(err, os.ErrNotExist) {
		pre, err := ecdh.X25519().GenerateKey(rand.Reader)
		if err != nil {
			return nil, err
		}
		id.Sign, id.PreKey = make([]byte, ed25519.SeedSize), pre.Bytes()
		if _, err := rand.Read(id.Sign); err != nil {
			return nil, err
		}
		id.OneTime, id.Peers = map[string][]byte{}, map[string]string{}
		return id, id.save()
	}
	if err != nil {
		return nil, err
	}
	if err := json.Unmarshal(raw, id); err != nil || len(id.Sign) != ed25519.SeedSize || id.OneTime == nil || id.Peers == nil {
		return nil, fmt.Errorf("identity file %s is damaged", path)
	}
	return id, nil
}

func (id *Identity) save() error {
	raw, err := json.Marshal(id)
	if err != nil {
		return err
	}
	if err := os.MkdirAll(filepath.Dir(id.path), 0700); err != nil {
		return err
	}
	tmp := id.path + ".tmp"
	if err := os.WriteFile(tmp, raw, 0600); err != nil {
		return err
	}
	return os.Rename(tmp, id.path)
}

func (id *Identity) signer() ed25519.PrivateKey { return ed25519.NewKeyFromSeed(id.Sign) }

func (id *Identity) public() []byte { return id.signer().Public().(ed25519.PublicKey) }

// Fingerprint is what two people compare in person to rule out a server that swaps keys.
func Fingerprint(identityKey []byte) string {
	sum := sha256.Sum256(identityKey)
	return hex.EncodeToString(sum[:16])
}

// Fingerprint returns this device's own fingerprint.
func (id *Identity) Fingerprint() string { return Fingerprint(id.public()) }

// PeerFingerprint returns the fingerprint of the key pinned for a user, or "" before first contact.
func (id *Identity) PeerFingerprint(user string) string {
	key, err := base64.StdEncoding.DecodeString(id.Peers[user])
	if err != nil || len(key) == 0 {
		return ""
	}
	return Fingerprint(key)
}

// pin trusts the first identity key seen for a user and refuses any other afterwards.
func (id *Identity) pin(user string, key []byte) error {
	enc := base64.StdEncoding.EncodeToString(key)
	if old := id.Peers[user]; old != "" && old != enc {
		return fmt.Errorf("the identity key of %s changed; compare fingerprints, then use Forget to accept the new one", user)
	}
	id.Peers[user] = enc
	return id.save()
}

// Forget drops a pinned key after the user has checked that the change is genuine.
func (id *Identity) Forget(user string) error {
	delete(id.Peers, user)
	return id.save()
}

// Publish uploads the public keys, with fresh one-time keys.
func (c *Client) Publish(id *Identity) error {
	fresh := []string{}
	for i := 0; i < oneTimeKeyCount; i++ {
		k, err := ecdh.X25519().GenerateKey(rand.Reader)
		if err != nil {
			return err
		}
		pub := base64.StdEncoding.EncodeToString(k.PublicKey().Bytes())
		id.OneTime[pub] = k.Bytes() // earlier ones stay until used: a message under way may need them
		fresh = append(fresh, pub)
	}
	if err := id.save(); err != nil { // before publishing, so that no message arrives for a lost key
		return err
	}
	pre, err := ecdh.X25519().NewPrivateKey(id.PreKey)
	if err != nil {
		return err
	}
	pub := pre.PublicKey().Bytes()
	return c.json(http.MethodPut, "/api/v1/keys", map[string]interface{}{
		"identity_key": id.public(), "signed_prekey": pub, "signature": ed25519.Sign(id.signer(), pub), "one_time_keys": fresh}, nil)
}

// transcript binds a message to its two people and to every key involved.
func (e *envelope) transcript(from, to string, prekey []byte) []byte {
	h := sha256.New()
	for _, part := range [][]byte{[]byte("halal-message-v1"), []byte(from), []byte(to), e.Identity, e.Ephemeral, e.OneTime, prekey} {
		var n [4]byte
		n[0], n[1], n[2], n[3] = byte(len(part)>>24), byte(len(part)>>16), byte(len(part)>>8), byte(len(part))
		h.Write(n[:])
		h.Write(part)
	}
	return h.Sum(nil)
}

func (e *envelope) signed(transcript []byte) []byte {
	sum := sha256.Sum256(e.Box)
	return bytes.Join([][]byte{transcript, e.Nonce, sum[:]}, nil)
}

func messageCipher(transcript []byte, secrets ...[]byte) (cipher.AEAD, error) {
	b, err := aes.NewCipher(prf(prf(transcript, string(bytes.Join(secrets, nil))), "message-key"))
	if err != nil {
		return nil, err
	}
	return cipher.NewGCM(b)
}

func agree(k *ecdh.PrivateKey, pub []byte) ([]byte, error) {
	p, err := ecdh.X25519().NewPublicKey(pub)
	if err != nil {
		return nil, err
	}
	return k.ECDH(p)
}

// Send encrypts text for one user. The server receives ciphertext only.
func (c *Client) Send(id *Identity, to, text string) error {
	var b struct {
		Identity  []byte `json:"identity_key"`
		PreKey    []byte `json:"signed_prekey"`
		Signature []byte `json:"signature"`
		OneTime   []byte `json:"one_time_key"`
	}
	if err := c.json(http.MethodGet, "/api/v1/users/"+pathEscape(to)+"/keys", nil, &b); err != nil {
		return err
	}
	if len(b.Identity) != ed25519.PublicKeySize || !ed25519.Verify(b.Identity, b.PreKey, b.Signature) {
		return errors.New("the published keys are not signed by their owner")
	}
	if err := id.pin(to, b.Identity); err != nil {
		return err
	}
	eph, err := ecdh.X25519().GenerateKey(rand.Reader)
	if err != nil {
		return err
	}
	secret, err := agree(eph, b.PreKey)
	if err != nil {
		return err
	}
	secrets := [][]byte{secret}
	if len(b.OneTime) > 0 {
		if secret, err = agree(eph, b.OneTime); err != nil {
			return err
		}
		secrets = append(secrets, secret)
	}
	e := envelope{V: envelopeVersion, Identity: id.public(), Ephemeral: eph.PublicKey().Bytes(), OneTime: b.OneTime, Nonce: make([]byte, 12)}
	if _, err := rand.Read(e.Nonce); err != nil {
		return err
	}
	ts := e.transcript(c.User, to, b.PreKey)
	gcm, err := messageCipher(ts, secrets...)
	if err != nil {
		return err
	}
	e.Box = gcm.Seal(nil, e.Nonce, []byte(text), ts)
	e.Signature = ed25519.Sign(id.signer(), e.signed(ts))
	raw, err := json.Marshal(e)
	if err != nil {
		return err
	}
	return c.json(http.MethodPost, "/api/v1/messages/send", map[string]string{"to": to,
		"ciphertext": base64.StdEncoding.EncodeToString(raw), "nonce": base64.StdEncoding.EncodeToString(e.Nonce)}, nil)
}

// Receive opens the messages after the given id. Their one-time keys are destroyed, so each message opens once:
// whoever steals the device later cannot decrypt what the server still holds.
func (c *Client) Receive(id *Identity, after int) ([]Message, error) {
	var in struct {
		Messages []struct {
			ID         int       `json:"id"`
			From       string    `json:"from"`
			To         string    `json:"to"`
			Ciphertext string    `json:"ciphertext"`
			SentAt     time.Time `json:"sent_at"`
		} `json:"messages"`
	}
	if err := c.json(http.MethodGet, "/api/v1/messages/inbox", nil, &in); err != nil {
		return nil, err
	}
	out := []Message{}
	for _, m := range in.Messages {
		if m.ID <= after || m.To != c.User {
			continue
		}
		text, err := c.open(id, m.From, m.Ciphertext)
		out = append(out, Message{ID: m.ID, From: m.From, Text: text, SentAt: m.SentAt, Err: err})
	}
	return out, id.save()
}

func (c *Client) open(id *Identity, from, ciphertext string) (string, error) {
	raw, err := base64.StdEncoding.DecodeString(ciphertext)
	if err != nil {
		return "", errors.New("not a message of this client")
	}
	var e envelope
	if err := json.Unmarshal(raw, &e); err != nil || e.V != envelopeVersion || len(e.Identity) != ed25519.PublicKeySize || len(e.Nonce) != 12 {
		return "", errors.New("not a message of this client")
	}
	pre, err := ecdh.X25519().NewPrivateKey(id.PreKey)
	if err != nil {
		return "", err
	}
	ts := e.transcript(from, c.User, pre.PublicKey().Bytes())
	if !ed25519.Verify(e.Identity, e.signed(ts), e.Signature) {
		return "", errors.New("the signature is wrong")
	}
	secret, err := agree(pre, e.Ephemeral)
	if err != nil {
		return "", err
	}
	secrets, used := [][]byte{secret}, ""
	if len(e.OneTime) > 0 {
		used = base64.StdEncoding.EncodeToString(e.OneTime)
		priv, ok := id.OneTime[used]
		if !ok {
			return "", errors.New("this message was already opened, or was meant for another device")
		}
		k, err := ecdh.X25519().NewPrivateKey(priv)
		if err != nil {
			return "", err
		}
		if secret, err = agree(k, e.Ephemeral); err != nil {
			return "", err
		}
		secrets = append(secrets, secret)
	}
	gcm, err := messageCipher(ts, secrets...)
	if err != nil {
		return "", err
	}
	plain, err := gcm.Open(nil, e.Nonce, e.Box, ts)
	if err != nil {
		return "", errors.New("the message was damaged or altered")
	}
	if err := id.pin(from, e.Identity); err != nil {
		return "", err
	}
	delete(id.OneTime, used)
	return string(plain), nil
}
