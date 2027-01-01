// Command halal-sync keeps a folder in step with Halal Cloud and exchanges messages, both end-to-end encrypted.
package main

import (
	"flag"
	"fmt"
	"os"
	"os/signal"
	"path/filepath"
	"strings"
	"syscall"
	"time"

	"github.com/halalos/halal-cloud/client"
)

const usage = `Usage:
  halal-sync [flags] sync DIR             bring DIR and the cloud together once
  halal-sync [flags] watch DIR            keep them together until interrupted
  halal-sync [flags] publish-keys         let others send you encrypted messages
  halal-sync [flags] send USER TEXT...    send an encrypted message
  halal-sync [flags] read [AFTER_ID]      open received messages (each opens once)
  halal-sync [flags] fingerprint [USER]   show a key fingerprint to compare in person

Secrets come from the environment, never from arguments:
  HALAL_PASSWORD         account password
  HALAL_TOTP             code from the authenticator app, if the account uses one
  HALAL_SYNC_PASSPHRASE  encryption passphrase for files; the server never sees it, and nobody can reset it

Flags:
`

func main() {
	if err := run(); err != nil {
		fmt.Fprintln(os.Stderr, "halal-sync:", err)
		os.Exit(1)
	}
}

func run() error {
	home, _ := os.UserConfigDir()
	server := flag.String("server", "http://127.0.0.1:8082", "server address")
	user := flag.String("user", "", "username")
	identity := flag.String("identity", filepath.Join(home, "halal-sync", "identity.json"), "file with this device's message keys")
	interval := flag.Duration("interval", 15*time.Second, "how often watch looks for local changes (at most 30s)")
	flag.Usage = func() { fmt.Fprint(os.Stderr, usage); flag.PrintDefaults() }
	flag.Parse()
	args := flag.Args()
	if len(args) == 0 || *user == "" {
		flag.Usage()
		return fmt.Errorf("a username and a command are required")
	}
	if args[0] == "fingerprint" {
		id, err := client.OpenIdentity(*identity)
		if err != nil {
			return err
		}
		if len(args) == 1 {
			fmt.Println(id.Fingerprint())
			return nil
		}
		if fp := id.PeerFingerprint(args[1]); fp != "" {
			fmt.Println(fp)
			return nil
		}
		return fmt.Errorf("no key seen for %s yet", args[1])
	}
	c, err := client.Login(*server, *user, os.Getenv("HALAL_PASSWORD"), os.Getenv("HALAL_TOTP"))
	if err != nil {
		return err
	}
	switch args[0] {
	case "sync", "watch":
		if len(args) != 2 {
			return fmt.Errorf("%s needs a folder", args[0])
		}
		if info, err := os.Stat(args[1]); err != nil || !info.IsDir() { // a missing folder must not look like "everything was deleted"
			return fmt.Errorf("%s is not a folder", args[1])
		}
		keys, err := client.DeriveKeys(*user, os.Getenv("HALAL_SYNC_PASSPHRASE"))
		if err != nil {
			return err
		}
		f := &client.Folder{Client: c, Keys: keys, Root: args[1], Log: func(s string, a ...interface{}) { fmt.Printf(s+"\n", a...) }}
		if args[0] == "sync" {
			r, err := f.Sync()
			fmt.Printf("uploaded %d, downloaded %d, deleted %d here and %d in the cloud, conflicts %d\n", r.Uploaded, r.Downloaded, r.DeletedLocally, r.DeletedRemotely, r.Conflicts)
			return err
		}
		stop, sig := make(chan struct{}), make(chan os.Signal, 1)
		signal.Notify(sig, os.Interrupt, syscall.SIGTERM)
		go func() { <-sig; close(stop) }()
		return f.Watch(stop, min(max(*interval, time.Second), 30*time.Second))
	}
	id, err := client.OpenIdentity(*identity)
	if err != nil {
		return err
	}
	switch args[0] {
	case "publish-keys":
		if err := c.Publish(id); err != nil {
			return err
		}
		fmt.Println("published; your fingerprint is", id.Fingerprint())
		return nil
	case "send":
		if len(args) < 3 {
			return fmt.Errorf("send needs a user and a text")
		}
		return c.Send(id, args[1], strings.Join(args[2:], " "))
	case "read":
		after := 0
		if len(args) > 1 {
			if _, err := fmt.Sscan(args[1], &after); err != nil {
				return fmt.Errorf("AFTER_ID must be a number")
			}
		}
		list, err := c.Receive(id, after)
		for _, m := range list {
			if m.Err != nil {
				fmt.Printf("#%d %s: cannot be opened: %v\n", m.ID, m.From, m.Err)
			} else {
				fmt.Printf("#%d %s %s: %s\n", m.ID, m.SentAt.Local().Format("2006-01-02 15:04"), m.From, m.Text)
			}
		}
		return err
	}
	return fmt.Errorf("unknown command %q", args[0])
}
