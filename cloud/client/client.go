// Package client is the device side of Halal Cloud: it encrypts files and messages before they leave the machine.
package client

import (
	"bytes"
	"encoding/json"
	"fmt"
	"io"
	"net/http"
	"net/url"
	"strings"
	"time"
)

// Client talks to one Halal Cloud server as one user.
type Client struct {
	BaseURL string
	User    string
	Token   string
	HTTP    *http.Client
}

// StatusError is a refusal by the server.
type StatusError struct {
	Code    int
	Message string
}

func (e *StatusError) Error() string { return fmt.Sprintf("server answered %d: %s", e.Code, e.Message) }

func hasStatus(err error, codes ...int) bool {
	se, ok := err.(*StatusError)
	if !ok {
		return false
	}
	for _, c := range codes {
		if se.Code == c {
			return true
		}
	}
	return false
}

// Login exchanges a password, and a TOTP code when the account uses one, for a session token.
func Login(baseURL, user, password, totp string) (*Client, error) {
	c := &Client{BaseURL: strings.TrimRight(baseURL, "/"), User: user, HTTP: &http.Client{}}
	var out struct {
		Token string `json:"token"`
	}
	err := c.json(http.MethodPost, "/api/v1/auth/login", map[string]string{"username": user, "password": password, "totp_code": totp}, &out)
	c.Token = out.Token
	return c, err
}

func (c *Client) send(method, path string, body io.Reader, headers ...string) (*http.Response, error) {
	req, err := http.NewRequest(method, c.BaseURL+path, body)
	if err != nil {
		return nil, err
	}
	if c.Token != "" {
		req.Header.Set("Authorization", "Bearer "+c.Token)
	}
	for i := 0; i+1 < len(headers); i += 2 {
		req.Header.Set(headers[i], headers[i+1])
	}
	resp, err := c.HTTP.Do(req)
	if err != nil {
		return nil, err
	}
	if resp.StatusCode/100 != 2 {
		defer resp.Body.Close()
		var e struct {
			Message string `json:"message"`
		}
		_ = json.NewDecoder(io.LimitReader(resp.Body, 1<<20)).Decode(&e)
		return nil, &StatusError{Code: resp.StatusCode, Message: e.Message}
	}
	return resp, nil
}

func decodeData(resp *http.Response, out interface{}) error {
	defer resp.Body.Close()
	env := struct {
		Data interface{} `json:"data"`
	}{Data: out}
	return json.NewDecoder(resp.Body).Decode(&env)
}

func (c *Client) json(method, path string, in, out interface{}) error {
	var body bytes.Buffer
	if in != nil {
		if err := json.NewEncoder(&body).Encode(in); err != nil {
			return err
		}
	}
	resp, err := c.send(method, path, &body, "Content-Type", "application/json")
	if err != nil {
		return err
	}
	return decodeData(resp, out)
}

func pathEscape(s string) string { return url.PathEscape(s) }

type remoteFile struct {
	ID     string `json:"id"`
	Path   string `json:"path"`
	SHA256 string `json:"sha256"`
}

type remoteChange struct {
	Seq     int64  `json:"seq"`
	FileID  string `json:"file_id"`
	Path    string `json:"path"`
	Deleted bool   `json:"deleted"`
	SHA256  string `json:"sha256"`
}

// changes returns everything after since, waiting up to wait for the first change.
func (c *Client) changes(since int64, wait time.Duration) ([]remoteChange, int64, error) {
	var all []remoteChange
	for {
		var page struct {
			Changes []remoteChange `json:"changes"`
			Next    int64          `json:"next"`
		}
		if err := c.json(http.MethodGet, fmt.Sprintf("/api/v1/files/changes?since=%d&wait=%d", since, int(wait/time.Second)), nil, &page); err != nil {
			return nil, since, err
		}
		if len(page.Changes) == 0 {
			return all, since, nil
		}
		all, since, wait = append(all, page.Changes...), page.Next, 0
	}
}

// upload stores body at path. expect is the version being replaced, or "" when the file must be new.
func (c *Client) upload(path, expect string, body io.Reader) (remoteFile, error) {
	cond := []string{"If-None-Match", "*"}
	if expect != "" {
		cond = []string{"If-Match", `"` + expect + `"`}
	}
	var f remoteFile
	resp, err := c.send(http.MethodPut, "/api/v1/files?path="+url.QueryEscape(path), body, append(cond, "Content-Type", "application/octet-stream")...)
	if err != nil {
		return f, err
	}
	return f, decodeData(resp, &f)
}
