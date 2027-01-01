//! Shows from the inside that the sandbox keeps a program away from what it
//! was not given. Each check has a counterpart where access is granted, so a
//! test cannot pass only because the probe itself is broken.
#![cfg(target_os = "linux")]

use serde_json::{json, Value};
use std::fs;
use std::io::Write;
use std::net::TcpListener;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::PathBuf;
use std::process::{Command, Output};

const BIN: &str = env!("CARGO_BIN_EXE_halal-runtime");

struct Env {
    dir: PathBuf,
}

impl Env {
    /// `None` if this kernel cannot isolate programs; the reason is printed.
    fn new(name: &str) -> Option<Self> {
        let probe = Command::new(BIN).arg("--sandbox-probe").output().unwrap();
        if !probe.status.success() {
            eprintln!(
                "SKIPPED {}: {}",
                name,
                String::from_utf8_lossy(&probe.stderr).trim()
            );
            return None;
        }
        let dir = std::env::temp_dir().join(format!("halal-rt-{}-{}", name, std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).unwrap();
        Some(Self { dir })
    }

    fn path(&self, s: &str) -> String {
        self.dir.join(s).to_str().unwrap().to_string()
    }

    fn command(&self, script: &str, changes: Value) -> Command {
        let mut m = json!({
            "app_id": "org.halalos.test", "version": "1.0", "entrypoint": "bash",
            "args": ["-c", script]
        });
        for (k, v) in changes.as_object().unwrap() {
            m[k] = v.clone();
        }
        let file = self.dir.join("manifest.json");
        fs::write(&file, m.to_string()).unwrap();
        let mut c = Command::new(BIN);
        c.arg("--run")
            .arg(file)
            .env("HALAL_APP_DATA_DIR", self.dir.join("data"));
        c
    }

    fn run(&self, script: &str, changes: Value) -> Output {
        self.command(script, changes).output().unwrap()
    }
}

impl Drop for Env {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn text(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).trim().to_string()
}

fn errors(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).trim().to_string()
}

#[test]
fn files_that_were_not_shared_do_not_exist_inside() {
    let Some(e) = Env::new("files") else { return };
    let (secret, shared) = (e.path("secret.txt"), e.path("shared"));
    fs::write(&secret, "private").unwrap();
    fs::set_permissions(&secret, fs::Permissions::from_mode(0o644)).unwrap();
    fs::create_dir(&shared).unwrap();
    fs::set_permissions(&shared, fs::Permissions::from_mode(0o755)).unwrap();
    fs::write(format!("{}/note", shared), "visible").unwrap();

    let script = format!(
        "cat {} || echo DENIED; cat {}/note; echo x > {}/note || echo READONLY",
        secret, shared, shared
    );
    let o = e.run(&script, json!({"read_only_paths": [shared]}));
    assert_eq!(text(&o), "DENIED\nvisibleREADONLY", "{}", errors(&o));

    // The same file is readable once the manifest asks for it.
    let o = e.run(
        &format!("cat {}", secret),
        json!({"read_only_paths": [secret]}),
    );
    assert_eq!(text(&o), "private", "{}", errors(&o));

    let o = e.run(
        "cat /etc/shadow /etc/machine-id; ls /root /run/dbus /sys; ls -d /home/*; \
         touch /usr/x /x; echo done",
        json!({}),
    );
    assert_eq!(text(&o), "/home/app\ndone");
}

#[test]
fn network_is_reachable_only_with_the_capability() {
    let Some(e) = Env::new("net") else { return };
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for s in listener.incoming() {
            let _ = s.unwrap().write_all(b"salaam\n");
        }
    });
    let script = format!(
        "exec 3<>/dev/tcp/127.0.0.1/{} || {{ echo BLOCKED; exit 7; }}; head -1 <&3",
        port
    );
    let o = e.run(&script, json!({}));
    assert_eq!((text(&o).as_str(), o.status.code()), ("BLOCKED", Some(7)));
    // Refused when the socket is created, by the seccomp filter.
    assert!(errors(&o).contains("Permission denied"), "{}", errors(&o));

    let granted = json!({
        "capabilities": ["network"],
        "resource_limits": {"max_memory_mb": 256, "max_cpu_pct": 50, "max_open_files": 64, "network_mode": "host"}
    });
    let o = e.run(&script, granted);
    assert_eq!(text(&o), "salaam", "{}", errors(&o));
}

#[test]
fn process_has_no_privileges_and_sees_no_other_processes() {
    let Some(e) = Env::new("proc") else { return };
    let o = e.run(
        "grep -E '^(CapEff|CapBnd|NoNewPrivs|Seccomp):' /proc/self/status | tr -d '\\t'; \
         ls /proc | grep -c '^[0-9]'; id -u; hostname; \
         mount -t tmpfs x /home/app 2>/dev/null || echo NOMOUNT; \
         unshare -Ur true 2>/dev/null || echo NOUSERNS",
        json!({}),
    );
    let out = text(&o);
    for line in [
        "CapEff:0000000000000000",
        "CapBnd:0000000000000000",
        "NoNewPrivs:1",
        "Seccomp:2",
        "halal-sandbox",
        "NOMOUNT",
        "NOUSERNS",
    ] {
        assert!(
            out.lines().any(|l| l == line),
            "{} missing in {}",
            line,
            out
        );
    }
    let numbers: Vec<u32> = out.lines().filter_map(|l| l.parse().ok()).collect();
    assert!(numbers[0] < 10, "sees {} processes", numbers[0]);
    assert_ne!(numbers[1], 0, "runs as root");
}

#[test]
fn devices_and_session_sockets_are_absent_by_default() {
    let Some(e) = Env::new("dev") else { return };
    let o = e.run(
        "ls /dev | sort | tr '\\n' ' '; ls -A $XDG_RUNTIME_DIR /tmp | grep -v : ; \
         echo \"[$DISPLAY$WAYLAND_DISPLAY$DBUS_SESSION_BUS_ADDRESS]\"",
        json!({"env_allowlist": ["DISPLAY", "WAYLAND_DISPLAY", "DBUS_SESSION_BUS_ADDRESS"]}),
    );
    let out = text(&o);
    let allowed = "fd full null ptmx pts random shm stderr stdin stdout tty urandom zero";
    for name in out.lines().next().unwrap().split_whitespace() {
        assert!(allowed.split(' ').any(|a| a == name), "unexpected {}", name);
    }
    assert!(out.ends_with("[]"), "{}", out);
}

#[test]
fn writable_paths_and_local_storage_persist() {
    let Some(e) = Env::new("write") else { return };
    let out_dir = e.path("out");
    let o = e.run(
        &format!(
            "echo result > {}/r; echo saved > ~/state; cat ~/state",
            out_dir
        ),
        json!({"writable_paths": [out_dir], "capabilities": ["local_storage"]}),
    );
    assert_eq!(text(&o), "saved", "{}", errors(&o));
    assert_eq!(
        fs::read_to_string(format!("{}/r", out_dir)).unwrap(),
        "result\n"
    );
    assert_ne!(fs::metadata(format!("{}/r", out_dir)).unwrap().uid(), 0);
    let o = e.run("cat ~/state", json!({"capabilities": ["local_storage"]}));
    assert_eq!(text(&o), "saved");
    // Without the capability the home directory is empty and temporary.
    let o = e.run("cat ~/state || echo EMPTY", json!({}));
    assert_eq!(text(&o), "EMPTY");
}

#[test]
fn memory_and_file_limits_hold() {
    let Some(e) = Env::new("limits") else { return };
    let limits = json!({
        "resource_limits": {"max_memory_mb": 64, "max_cpu_pct": 50, "max_open_files": 32}
    });
    let o = e.run(
        "ulimit -n; ulimit -d; x=$(head -c 150000000 /dev/zero | tr '\\0' a); echo ${#x}",
        limits,
    );
    let out = text(&o);
    assert!(out.starts_with("32\n65536"), "{}", out);
    assert!(!out.contains("150000000"), "{}", out);
}

#[test]
fn exit_status_and_output_are_passed_on() {
    let Some(e) = Env::new("exit") else { return };
    let o = e.run("echo out; echo err >&2; exit 42", json!({}));
    assert_eq!(o.status.code(), Some(42));
    assert_eq!(text(&o), "out");
    assert!(errors(&o).ends_with("err"));
    let o = e.run("kill -9 $$", json!({}));
    assert_eq!(o.status.code(), Some(137));
}

#[test]
fn nothing_runs_when_isolation_is_unavailable() {
    let Some(e) = Env::new("closed") else { return };
    let marker = e.path("out");
    fs::create_dir(&marker).unwrap();
    fs::set_permissions(&marker, fs::Permissions::from_mode(0o777)).unwrap();
    let inner = e.command(
        &format!("touch {}/ran", marker),
        json!({"writable_paths": [marker]}),
    );
    // In a user namespace where no further one may be created.
    let mut c = Command::new("unshare");
    c.args(["-r", "sh", "-c"])
        .arg("echo 0 > /proc/sys/user/max_user_namespaces && exec \"$0\" \"$@\"")
        .arg(inner.get_program())
        .args(inner.get_args());
    let o = c.output().unwrap();
    assert!(!o.status.success());
    let err = errors(&o);
    assert!(err.contains("was not started"), "{}", err);
    assert!(!e.dir.join("out/ran").exists());
}

#[test]
fn manifests_cannot_ask_for_sockets_or_devices_as_paths() {
    let Some(e) = Env::new("paths") else { return };
    for p in ["/run", "/dev", "/proc", "/", "/home"] {
        let o = e.run("echo RAN", json!({"read_only_paths": [p]}));
        assert!(!o.status.success() && !text(&o).contains("RAN"), "{}", p);
    }
    let link = e.path("link");
    std::os::unix::fs::symlink("/etc", &link).unwrap();
    let o = e.run("echo RAN", json!({"writable_paths": [link]}));
    assert!(!text(&o).contains("RAN"));
}
