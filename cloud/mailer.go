package main

import (
	"context"
	"crypto/tls"
	"encoding/base64"
	"errors"
	"log"
	"mime"
	"net"
	"net/smtp"
	"os"
	"strings"
	"time"
)

// Mailer delivers a plain-text message. Send returns nil only when the mail server accepted it.
type Mailer interface {
	Send(ctx context.Context, to, subject, body string) error
}

// smtpMailer submits mail to one SMTP server. It insists on TLS unless the server is on this machine.
type smtpMailer struct {
	addr, user, pass, from string
}

// mailerFromEnv returns nil when HALAL_SMTP_ADDR is not set.
func mailerFromEnv() (Mailer, error) {
	addr := os.Getenv("HALAL_SMTP_ADDR")
	if addr == "" {
		return nil, nil
	}
	m := smtpMailer{addr: addr, user: os.Getenv("HALAL_SMTP_USER"), pass: os.Getenv("HALAL_SMTP_PASSWORD"), from: os.Getenv("HALAL_SMTP_FROM")}
	if _, _, err := net.SplitHostPort(addr); err != nil {
		return nil, errors.New("HALAL_SMTP_ADDR must be host:port")
	}
	if !validEmail(m.from) {
		return nil, errors.New("HALAL_SMTP_FROM must be an e-mail address")
	}
	return m, nil
}

func (m smtpMailer) Send(ctx context.Context, to, subject, body string) error {
	if !validEmail(to) {
		return errors.New("invalid recipient address")
	}
	host, port, err := net.SplitHostPort(m.addr)
	if err != nil {
		return err
	}
	var conn net.Conn
	if port == "465" {
		conn, err = (&tls.Dialer{Config: &tls.Config{ServerName: host}}).DialContext(ctx, "tcp", m.addr)
	} else {
		conn, err = (&net.Dialer{}).DialContext(ctx, "tcp", m.addr)
	}
	if err != nil {
		return err
	}
	if dl, ok := ctx.Deadline(); ok {
		_ = conn.SetDeadline(dl)
	}
	c, err := smtp.NewClient(conn, host)
	if err != nil {
		conn.Close()
		return err
	}
	defer c.Close()
	ip := net.ParseIP(host)
	local := host == "localhost" || (ip != nil && ip.IsLoopback())
	if ok, _ := c.Extension("STARTTLS"); ok && port != "465" {
		if err := c.StartTLS(&tls.Config{ServerName: host}); err != nil {
			return err
		}
	} else if port != "465" && !local {
		return errors.New("the mail server does not offer TLS")
	}
	if m.user != "" {
		if err := c.Auth(smtp.PlainAuth("", m.user, m.pass, host)); err != nil {
			return err
		}
	}
	if err := c.Mail(m.from); err != nil {
		return err
	}
	if err := c.Rcpt(to); err != nil {
		return err
	}
	w, err := c.Data()
	if err != nil {
		return err
	}
	if _, err := w.Write(composeMail(m.from, to, subject, body, time.Now())); err != nil {
		return err
	}
	if err := w.Close(); err != nil { // the server answers here whether it took the message
		return err
	}
	_ = c.Quit()
	return nil
}

func composeMail(from, to, subject, body string, now time.Time) []byte {
	enc := base64.StdEncoding.EncodeToString([]byte(body))
	var b strings.Builder
	b.WriteString("From: " + from + "\r\nTo: " + to + "\r\nSubject: " + mime.QEncoding.Encode("utf-8", subject) +
		"\r\nDate: " + now.Format(time.RFC1123Z) + "\r\nMIME-Version: 1.0\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Transfer-Encoding: base64\r\n\r\n")
	for len(enc) > 76 {
		b.WriteString(enc[:76] + "\r\n")
		enc = enc[76:]
	}
	b.WriteString(enc + "\r\n")
	return []byte(b.String())
}

// logMailFailure logs why delivery failed without the message, which contains the token.
func logMailFailure(err error) { log.Printf("mail: %v", err) }
