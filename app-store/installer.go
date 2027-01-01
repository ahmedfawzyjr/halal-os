package main

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"net/http"
	"os"
	"os/exec"
	"regexp"
	"strings"
	"time"
)

// Source says where an app really comes from. The store never unpacks files
// itself: apt and flatpak verify their repositories' signatures.
type Source struct {
	Type    string `json:"type"` // builtin | apt | flatpak
	Package string `json:"package,omitempty"`
}

var (
	slugRE    = regexp.MustCompile(`^[a-z0-9][a-z0-9-]{1,48}$`)
	packageRE = regexp.MustCompile(`^[A-Za-z0-9][A-Za-z0-9+._-]{1,120}$`)

	errNoSource = errors.New("this app has no installable source yet")
	errBuiltin  = errors.New("this app is part of Halal OS and cannot be installed or removed separately")
)

const (
	flathubRepo     = "https://dl.flathub.org/repo/flathub.flatpakrepo"
	flathubBetaRepo = "https://dl.flathub.org/beta-repo/flathub-beta.flatpakrepo"
)

// backportsList holds newer versions, rebuilt by Debian for this release. apt
// takes nothing from it unless asked with -t.
var backportsList = "/etc/apt/sources.list.d/halal-backports.list"

func (s Source) check() error {
	switch s.Type {
	case "builtin":
		return errBuiltin
	case "apt", "flatpak":
		if !packageRE.MatchString(s.Package) {
			return fmt.Errorf("invalid package name %q", s.Package)
		}
		return nil
	}
	return errNoSource
}

// Installer changes the system. Tests replace it.
type Installer interface {
	Apply(ctx context.Context, action, slug string) error
	Version(src Source) string // "" when not installed
}

// systemInstaller asks systemd to run halal-store-<action>@<slug>.service as
// root. A polkit rule lets the store's user start only those units, and the
// unit looks the slug up in the compiled catalog, so nothing else can be run.
type systemInstaller struct{}

func (systemInstaller) Apply(ctx context.Context, action, slug string) error {
	unit := fmt.Sprintf("halal-store-%s@%s.service", action, slug)
	out, err := exec.CommandContext(ctx, "systemctl", "start", "--no-ask-password", unit).CombinedOutput()
	if err != nil {
		return fmt.Errorf("%s: %v: %s", unit, err, strings.TrimSpace(string(out)))
	}
	return nil
}

func (systemInstaller) Version(src Source) string {
	switch src.Type {
	case "apt":
		out, err := exec.Command("dpkg-query", "-W", "-f", "${db:Status-Status} ${Version}", src.Package).Output()
		if err != nil {
			return ""
		}
		status, version, _ := strings.Cut(string(out), " ")
		if status != "installed" {
			return ""
		}
		return version
	case "flatpak":
		out, err := exec.Command("flatpak", "info", "--system", src.Package).Output()
		if err != nil {
			return ""
		}
		for _, line := range strings.Split(string(out), "\n") {
			if key, value, ok := strings.Cut(line, ":"); ok && strings.TrimSpace(key) == "Version" {
				return strings.TrimSpace(value)
			}
		}
		return "installed"
	}
	return ""
}

// packageCommands lists the commands that install or remove a source.
func packageCommands(action string, src Source) ([][]string, error) {
	if err := src.check(); err != nil {
		return nil, err
	}
	switch action + " " + src.Type {
	case "install apt":
		return [][]string{{"apt-get", "update"}, {"apt-get", "install", "-y", "--no-remove", "--", src.Package}}, nil
	case "beta apt":
		return [][]string{{"apt-get", "update"}, {"apt-get", "install", "-y", "--no-remove", "-t", "stable-backports", "--", src.Package}}, nil
	case "beta flatpak":
		return [][]string{
			{"flatpak", "remote-add", "--system", "--if-not-exists", "flathub", flathubRepo},
			{"flatpak", "remote-add", "--system", "--if-not-exists", "flathub-beta", flathubBetaRepo},
			{"flatpak", "install", "--system", "--noninteractive", "flathub-beta", src.Package},
		}, nil
	case "remove apt":
		return [][]string{{"apt-get", "remove", "-y", "--", src.Package}}, nil
	case "install flatpak":
		return [][]string{
			{"flatpak", "remote-add", "--system", "--if-not-exists", "flathub", flathubRepo},
			{"flatpak", "install", "--system", "--noninteractive", "flathub", src.Package},
		}, nil
	case "remove flatpak":
		return [][]string{{"flatpak", "uninstall", "--system", "--noninteractive", src.Package}}, nil
	}
	return nil, fmt.Errorf("unknown action %q", action)
}

// backportsSource names the backports of the Debian release in os-release.
func backportsSource(release string) (string, error) {
	for _, line := range strings.Split(release, "\n") {
		if name, ok := strings.CutPrefix(line, "VERSION_CODENAME="); ok && slugRE.MatchString(strings.Trim(name, `"`)) {
			return fmt.Sprintf("deb http://deb.debian.org/debian %s-backports main contrib\n", strings.Trim(name, `"`)), nil
		}
	}
	return "", errors.New("this system has no test versions: its Debian release is unknown")
}

// runPackageAction is the root side, started by the systemd unit.
func runPackageAction(action, slug string) error {
	for _, app := range defaultCatalog() {
		if app.Slug != slug {
			continue
		}
		commands, err := packageCommands(action, app.Source)
		if err != nil {
			return err
		}
		if action == "beta" && app.Source.Type == "apt" {
			release, err := os.ReadFile("/etc/os-release")
			if err != nil {
				return err
			}
			list, err := backportsSource(string(release))
			if err != nil {
				return err
			}
			if err := os.WriteFile(backportsList, []byte(list), 0o644); err != nil {
				return err
			}
			commands[1][5] = strings.Fields(list)[2]
		}
		for _, argv := range commands {
			cmd := exec.Command(argv[0], argv[1:]...)
			cmd.Env = append(os.Environ(), "DEBIAN_FRONTEND=noninteractive")
			cmd.Stdout, cmd.Stderr = os.Stdout, os.Stderr
			if err := cmd.Run(); err != nil {
				return fmt.Errorf("%s: %w", strings.Join(argv, " "), err)
			}
		}
		return nil
	}
	return fmt.Errorf("%q is not in the catalog", slug)
}

// Job is one install or removal; they take minutes, so clients poll it.
type Job struct {
	ID       string    `json:"id"`
	Slug     string    `json:"slug"`
	Action   string    `json:"action"`
	State    string    `json:"state"` // running | done | failed
	Error    string    `json:"error,omitempty"`
	Version  string    `json:"version,omitempty"`
	Started  time.Time `json:"started"`
	Finished time.Time `json:"finished,omitzero"`
}

const maxJobs = 100

// startJob must be called with s.mu held. One job per app runs at a time.
func (s *StoreServer) startJob(action string, app AppItem) (Job, bool) {
	for _, j := range s.jobs {
		if j.Slug == app.Slug && j.State == "running" {
			return *j, false
		}
	}
	s.jobSeq++
	job := &Job{ID: fmt.Sprint(s.jobSeq), Slug: app.Slug, Action: action, State: "running", Started: time.Now().UTC()}
	s.jobs = append(s.jobs, job)
	if len(s.jobs) > maxJobs {
		s.jobs = s.jobs[len(s.jobs)-maxJobs:]
	}
	go s.runJob(job, app)
	return *job, true
}

func (s *StoreServer) runJob(job *Job, app AppItem) {
	s.installLock.Lock() // apt and flatpak allow one writer
	ctx, cancel := context.WithTimeout(context.Background(), 30*time.Minute)
	err := s.installer.Apply(ctx, job.Action, job.Slug)
	cancel()
	version := s.installer.Version(app.Source)
	s.installLock.Unlock()
	if err == nil && (version != "") != (job.Action != "remove") {
		err = errors.New("the package manager finished but the app's state did not change")
	}

	s.mu.Lock()
	defer s.mu.Unlock()
	job.Finished = time.Now().UTC()
	job.Version = version
	job.State = "done"
	if err != nil {
		job.State, job.Error = "failed", err.Error()
	}
	for i := range s.catalog {
		if s.catalog[i].Slug == job.Slug {
			if err == nil && job.Action != "remove" {
				s.catalog[i].Downloads++
			}
			s.catalog[i].Installed, s.catalog[i].Version = version != "", version
		}
	}
	_ = s.saveCatalogStateLocked()
}

func (s *StoreServer) jobsHandler(w http.ResponseWriter, r *http.Request) {
	setCORS(w)
	id := strings.TrimPrefix(r.URL.Path, "/api/v1/jobs/")
	s.mu.RLock()
	defer s.mu.RUnlock()
	for _, j := range s.jobs {
		if j.ID == id {
			_ = json.NewEncoder(w).Encode(Response{Status: "Success", Message: j.State, Data: *j})
			return
		}
	}
	w.WriteHeader(http.StatusNotFound)
	_ = json.NewEncoder(w).Encode(Response{Status: "Error", Message: "Job not found"})
}

func (s *StoreServer) startPackageAction(w http.ResponseWriter, action string, app AppItem) {
	if err := app.Source.check(); err != nil {
		w.WriteHeader(http.StatusConflict)
		_ = json.NewEncoder(w).Encode(Response{Status: "Error", Message: err.Error()})
		return
	}
	job, started := s.startJob(action, app)
	msg := fmt.Sprintf("%s of '%s' started", action, app.Name)
	if !started {
		msg = fmt.Sprintf("'%s' already has a running %s", app.Name, job.Action)
	}
	w.WriteHeader(http.StatusAccepted)
	_ = json.NewEncoder(w).Encode(Response{Status: "Success", Message: msg, Data: job})
}
