package main

import (
	"archive/tar"
	"compress/gzip"
	"crypto/ed25519"
	"crypto/rand"
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"io/fs"
	"os"
	"os/exec"
	"path/filepath"
	"regexp"
	"strconv"
	"strings"
	"time"
)

const (
	maxBundleBytes   = 2 << 30
	maxUnpackedBytes = 8 << 30
)

// releaseVersionRE is the only thing accepted in paths and unit names.
var releaseVersionRE = regexp.MustCompile(`^[0-9]{1,5}\.[0-9]{1,5}\.[0-9]{1,5}$`)

// OSRelease describes one signed bundle: a tar.gz holding bin/ and share/.
type OSRelease struct {
	Version     string    `json:"version"`
	Channel     string    `json:"channel"`
	Bundle      string    `json:"bundle"` // address, absolute or next to the release file
	SHA256      string    `json:"sha256"`
	Notes       string    `json:"notes"`
	PublishedAt time.Time `json:"published_at"`
	Signature   string    `json:"signature_hex"`
}

func (r OSRelease) signedBytes() []byte {
	return []byte(fmt.Sprintf("halal-os-release|%s|%s|%s", r.Version, r.Channel, strings.ToLower(r.SHA256)))
}

func (r OSRelease) verify(pub ed25519.PublicKey) error {
	sig, err := hex.DecodeString(r.Signature)
	if err != nil || !releaseVersionRE.MatchString(r.Version) || !ed25519.Verify(pub, r.signedBytes(), sig) {
		return errors.New("release signature is not valid")
	}
	return nil
}

func newerVersion(a, b string) bool {
	x, y := strings.Split(a, "."), strings.Split(b, ".")
	for i := 0; i < 3; i++ {
		var n, m int
		if i < len(x) {
			n, _ = strconv.Atoi(x[i])
		}
		if i < len(y) {
			m, _ = strconv.Atoi(y[i])
		}
		if n != m {
			return n > m
		}
	}
	return false
}

// updateLayout is where versions live. root holds releases/<version> and the
// links "current" and "previous"; everything else points through "current".
type updateLayout struct {
	root, pubKey, staged string
	restart              func() error // restarts the services and checks them
}

var systemLayout = updateLayout{
	root:    "/opt/halal-os",
	pubKey:  "/etc/halal-os/update.pub",
	staged:  "/var/lib/halal-os/microservices/updater/staged",
	restart: restartServices,
}

func (l updateLayout) publicKey() (ed25519.PublicKey, error) {
	raw, err := os.ReadFile(l.pubKey)
	if err != nil {
		return nil, fmt.Errorf("updates are off: no release key at %s", l.pubKey)
	}
	key, err := hex.DecodeString(strings.TrimSpace(string(raw)))
	if err != nil || len(key) != ed25519.PublicKeySize {
		return nil, fmt.Errorf("%s is not an Ed25519 key in hex", l.pubKey)
	}
	return key, nil
}

func (l updateLayout) linkVersion(link string) string {
	target, err := os.Readlink(filepath.Join(l.root, link))
	if err != nil {
		return ""
	}
	return filepath.Base(target)
}

func (l updateLayout) currentVersion() string { return l.linkVersion("current") }

// setLink replaces a link atomically.
func (l updateLayout) setLink(link, version string) error {
	tmp := filepath.Join(l.root, "."+link+".new")
	_ = os.Remove(tmp)
	if err := os.Symlink(filepath.Join("releases", version), tmp); err != nil {
		return err
	}
	return os.Rename(tmp, filepath.Join(l.root, link))
}

// switchTo makes version current and goes back by itself if services fail.
func (l updateLayout) switchTo(version string) error {
	old := l.currentVersion()
	if old == "" {
		return errors.New("no current version to return to")
	}
	if err := l.setLink("current", version); err != nil {
		return err
	}
	if err := l.restart(); err != nil {
		if back := l.setLink("current", old); back != nil {
			return fmt.Errorf("%w; going back to %s failed: %v", err, old, back)
		}
		if again := l.restart(); again != nil {
			return fmt.Errorf("%w; went back to %s, whose services also fail: %v", err, old, again)
		}
		return fmt.Errorf("%s did not start, went back to %s: %w", version, old, err)
	}
	return l.setLink("previous", old)
}

// applyStaged runs as root. The staged directory belongs to the unprivileged
// service, so the bundle is copied to a root-only file while it is hashed.
func (l updateLayout) applyStaged(version string) error {
	if !releaseVersionRE.MatchString(version) {
		return fmt.Errorf("invalid version %q", version)
	}
	pub, err := l.publicKey()
	if err != nil {
		return err
	}
	raw, err := os.ReadFile(filepath.Join(l.staged, version+".json"))
	if err != nil {
		return err
	}
	var rel OSRelease
	if err := json.Unmarshal(raw, &rel); err != nil {
		return err
	}
	if err := rel.verify(pub); err != nil {
		return err
	}
	if rel.Version != version || !newerVersion(version, l.currentVersion()) {
		return fmt.Errorf("%s is not newer than %s", rel.Version, l.currentVersion())
	}
	releases := filepath.Join(l.root, "releases")
	work, err := os.MkdirTemp(releases, ".new-")
	if err != nil {
		return err
	}
	defer os.RemoveAll(work)
	bundle := filepath.Join(work, "bundle.tar.gz")
	sum, err := copyHashed(filepath.Join(l.staged, version+".tar.gz"), bundle)
	if err != nil {
		return err
	}
	if sum != strings.ToLower(rel.SHA256) {
		return errors.New("bundle does not match the signed SHA-256")
	}
	tree := filepath.Join(work, "tree")
	if err := unpack(bundle, tree); err != nil {
		return err
	}
	if info, err := os.Stat(filepath.Join(tree, "bin", "halal-microservices")); err != nil || !info.Mode().IsRegular() {
		return errors.New("bundle has no bin/halal-microservices")
	}
	target := filepath.Join(releases, version)
	if err := os.RemoveAll(target); err != nil {
		return err
	}
	if err := os.Rename(tree, target); err != nil {
		return err
	}
	if err := l.switchTo(version); err != nil {
		return err
	}
	_ = os.Remove(filepath.Join(l.staged, version+".tar.gz"))
	_ = os.Remove(filepath.Join(l.staged, version+".json"))
	return nil
}

func (l updateLayout) rollback() error {
	previous := l.linkVersion("previous")
	if previous == "" {
		return errors.New("no previous version")
	}
	return l.switchTo(previous)
}

// updateResult survives the service restart that an update causes.
type updateResult struct {
	Action   string    `json:"action"`
	Error    string    `json:"error,omitempty"`
	Finished time.Time `json:"finished"`
}

// record saves how a root step ended and returns its error unchanged.
func (l updateLayout) record(action string, err error) error {
	res := updateResult{Action: action, Finished: time.Now().UTC().Truncate(time.Second)}
	if err != nil {
		res.Error = err.Error()
	}
	raw, _ := json.Marshal(res)
	if werr := os.WriteFile(filepath.Join(l.root, "last-result.json"), raw, 0644); err == nil {
		err = werr
	}
	return err
}

func (l updateLayout) lastResult() *updateResult {
	raw, err := os.ReadFile(filepath.Join(l.root, "last-result.json"))
	var res updateResult
	if err != nil || json.Unmarshal(raw, &res) != nil {
		return nil
	}
	return &res
}

func copyHashed(from, to string) (string, error) {
	in, err := os.Open(from)
	if err != nil {
		return "", err
	}
	defer in.Close()
	out, err := os.OpenFile(to, os.O_CREATE|os.O_EXCL|os.O_WRONLY, 0600)
	if err != nil {
		return "", err
	}
	h := sha256.New()
	_, err = io.Copy(io.MultiWriter(out, h), io.LimitReader(in, maxBundleBytes))
	if cerr := out.Close(); err == nil {
		err = cerr
	}
	return hex.EncodeToString(h.Sum(nil)), err
}

// unpack accepts only directories and regular files inside dir.
func unpack(bundle, dir string) error {
	f, err := os.Open(bundle)
	if err != nil {
		return err
	}
	defer f.Close()
	gz, err := gzip.NewReader(f)
	if err != nil {
		return err
	}
	if err := os.Mkdir(dir, 0755); err != nil {
		return err
	}
	left := int64(maxUnpackedBytes)
	for tr := tar.NewReader(gz); ; {
		h, err := tr.Next()
		if err == io.EOF {
			return nil
		}
		if err != nil {
			return err
		}
		if !filepath.IsLocal(h.Name) {
			return fmt.Errorf("bundle has an unsafe path %q", h.Name)
		}
		path := filepath.Join(dir, h.Name)
		switch h.Typeflag {
		case tar.TypeDir:
			if err := os.MkdirAll(path, 0755); err != nil {
				return err
			}
		case tar.TypeReg:
			if left -= h.Size; left < 0 {
				return errors.New("bundle unpacks to too much data")
			}
			if err := os.MkdirAll(filepath.Dir(path), 0755); err != nil {
				return err
			}
			mode := fs.FileMode(0644)
			if h.Mode&0111 != 0 {
				mode = 0755
			}
			out, err := os.OpenFile(path, os.O_CREATE|os.O_EXCL|os.O_WRONLY, mode)
			if err != nil {
				return err
			}
			_, err = io.Copy(out, tr)
			if cerr := out.Close(); err == nil {
				err = cerr
			}
			if err != nil {
				return err
			}
		default:
			return fmt.Errorf("bundle entry %q is not a file or directory", h.Name)
		}
	}
}

// restartServices restarts the enabled Halal OS services and waits until each
// has stayed up for a few seconds.
func restartServices() error {
	var units []string
	for _, name := range []string{"halal-browser-setup", "halal-ai", "halal-store", "halal-cloud", "halal-microservices", "halal-shell", "halal-browser-proxy"} {
		if exec.Command("systemctl", "--quiet", "is-enabled", name+".service").Run() == nil {
			units = append(units, name+".service")
		}
	}
	if out, err := exec.Command("systemctl", append([]string{"restart"}, units...)...).CombinedOutput(); err != nil {
		return fmt.Errorf("restart: %v: %s", err, strings.TrimSpace(string(out)))
	}
	time.Sleep(8 * time.Second)
	for _, unit := range units {
		out, _ := exec.Command("systemctl", "show", "-p", "ActiveState", "-p", "NRestarts", unit).Output()
		if state := string(out); !strings.Contains(state, "ActiveState=active\n") || !strings.Contains(state, "NRestarts=0\n") {
			return fmt.Errorf("%s is not running (%s)", unit, strings.Join(strings.Fields(state), " "))
		}
	}
	return nil
}

// generateUpdateKey and signBundle are for the maintainer's own machine; the
// private key must never be on an installed system.
func generateUpdateKey(path string) error {
	pub, priv, err := ed25519.GenerateKey(rand.Reader)
	if err != nil {
		return err
	}
	f, err := os.OpenFile(path, os.O_CREATE|os.O_EXCL|os.O_WRONLY, 0600)
	if err != nil {
		return err
	}
	defer f.Close()
	if _, err := fmt.Fprintln(f, hex.EncodeToString(priv.Seed())); err != nil {
		return err
	}
	fmt.Println(hex.EncodeToString(pub))
	return nil
}

func signBundle(bundle, keyPath, version, channel, notes string) (OSRelease, error) {
	rel := OSRelease{Version: version, Channel: channel, Bundle: filepath.Base(bundle), Notes: notes, PublishedAt: time.Now().UTC().Truncate(time.Second)}
	if !releaseVersionRE.MatchString(version) {
		return rel, fmt.Errorf("version must look like 2.1.0, got %q", version)
	}
	raw, err := os.ReadFile(keyPath)
	if err != nil {
		return rel, err
	}
	seed, err := hex.DecodeString(strings.TrimSpace(string(raw)))
	if err != nil || len(seed) != ed25519.SeedSize {
		return rel, errors.New("the key file must hold a 32-byte seed in hex")
	}
	f, err := os.Open(bundle)
	if err != nil {
		return rel, err
	}
	defer f.Close()
	h := sha256.New()
	if _, err := io.Copy(h, f); err != nil {
		return rel, err
	}
	rel.SHA256 = hex.EncodeToString(h.Sum(nil))
	rel.Signature = hex.EncodeToString(ed25519.Sign(ed25519.NewKeyFromSeed(seed), rel.signedBytes()))
	return rel, nil
}
