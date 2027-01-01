//! Clipboard, display and D-Bus permissions against a real X server and a
//! real message bus. Skipped with a message where these are not installed.
#![cfg(target_os = "linux")]

use serde_json::json;
use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const BIN: &str = env!("CARGO_BIN_EXE_halal-runtime");

struct Helper(Child);

impl Drop for Helper {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn start(cmd: &mut Command) -> Helper {
    Helper(
        cmd.stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    )
}

fn wait_for(what: &str, mut ready: impl FnMut() -> bool) {
    let started = Instant::now();
    while !ready() {
        assert!(started.elapsed() < Duration::from_secs(15), "{}", what);
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// True if the test can run here. Prints why if it cannot.
fn available(test: &str, tools: &[&str]) -> bool {
    for t in tools {
        let found = ["/usr/bin", "/bin", "/usr/local/bin"]
            .iter()
            .any(|d| Path::new(d).join(t).exists());
        if !found {
            eprintln!("SKIPPED {}: '{}' is not installed", test, t);
            return false;
        }
    }
    let probe = Command::new(BIN).arg("--sandbox-probe").output().unwrap();
    if !probe.status.success() {
        eprintln!("SKIPPED {}: this kernel cannot isolate programs", test);
    }
    probe.status.success()
}

fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("halal-rt-{}-{}", name, std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    fs::set_permissions(&d, fs::Permissions::from_mode(0o755)).unwrap();
    d
}

fn sandboxed(dir: &Path, script: &str, caps: &[&str], env: &[(&str, &str)]) -> (String, String) {
    let m = json!({
        "app_id": "org.halalos.desk", "version": "1", "entrypoint": "sh",
        "args": ["-c", script], "capabilities": caps
    });
    let file = dir.join("m.json");
    fs::write(&file, m.to_string()).unwrap();
    let o = Command::new(BIN)
        .arg("--run")
        .arg(&file)
        .envs(env.iter().copied())
        .env_remove("WAYLAND_DISPLAY")
        .output()
        .unwrap();
    (
        String::from_utf8_lossy(&o.stdout).trim().to_string(),
        String::from_utf8_lossy(&o.stderr).trim().to_string(),
    )
}

#[test]
fn clipboard_is_readable_only_with_its_own_permission() {
    if !available("clipboard", &["Xvfb", "xclip", "xauth"]) {
        return;
    }
    let dir = temp("x11");
    let auth = dir.join("auth");
    let number = 300 + std::process::id() % 600;
    let display = format!(":{}", number);
    fs::write(&auth, "").unwrap();
    let cookie = Command::new("xauth")
        .arg("-f")
        .arg(&auth)
        .args(["add", &display, "MIT-MAGIC-COOKIE-1"])
        .arg("0123456789abcdef0123456789abcdef")
        .status()
        .unwrap();
    assert!(cookie.success());
    let _x = start(
        Command::new("Xvfb")
            .arg(&display)
            .arg("-auth")
            .arg(&auth)
            .args(["-nolisten", "tcp"]),
    );
    let socket = format!("/tmp/.X11-unix/X{}", number);
    wait_for("X server", || Path::new(&socket).exists());
    let env = [
        ("DISPLAY", display.as_str()),
        ("XAUTHORITY", auth.to_str().unwrap()),
    ];
    let xclip = |args: &[&str]| {
        let mut c = Command::new("xclip");
        c.args(["-selection", "clipboard"]).args(args).envs(env);
        c
    };
    let mut owner = xclip(&["-i", "-quiet"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    owner.stdin.take().unwrap().write_all(b"my secret").unwrap();
    let _owner = Helper(owner);
    wait_for("clipboard owner", || {
        xclip(&["-o"])
            .output()
            .is_ok_and(|o| o.stdout == b"my secret")
    });

    let read = "timeout 5 xclip -selection clipboard -o";
    let (out, _) = sandboxed(&dir, read, &[], &env);
    assert_eq!(out, "", "no display permission");

    // The app reaches the display, but the clipboard stays empty.
    let probe = format!("xauth list >/dev/null 2>&1; {} ; echo \"rc=$?\"", read);
    let (out, err) = sandboxed(&dir, &probe, &["display"], &env);
    assert!(!out.contains("my secret"), "{}", out);
    assert!(out.contains("rc="), "{}", err);
    assert!(!err.contains("Can't open display"), "{}", err);

    let (out, err) = sandboxed(&dir, read, &["display", "clipboard"], &env);
    assert_eq!(out, "my secret", "{}", err);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn location_permission_opens_a_filtered_bus_only() {
    if !available(
        "location",
        &["dbus-daemon", "dbus-send", "gdbus", "xdg-dbus-proxy"],
    ) {
        return;
    }
    let dir = temp("bus");
    let config = dir.join("bus.conf");
    fs::write(
        &config,
        "<busconfig><listen>unix:path=/dev/null/x</listen>\
         <auth>EXTERNAL</auth><policy context='default'><allow user='*'/><allow own='*'/>\
         <allow send_destination='*'/><allow receive_sender='*'/></policy></busconfig>",
    )
    .unwrap();
    let socket = dir.join("sock");
    let address = format!("unix:path={}", socket.display());
    let _bus = start(
        Command::new("dbus-daemon")
            .arg(format!("--config-file={}", config.display()))
            .args(["--nofork", "--address", &address]),
    );
    wait_for("message bus", || socket.exists());
    // Another client of the bus. Its connection is the first one, `:1.0`.
    let _other = start(Command::new("gdbus").args([
        "monitor",
        "--address",
        &address,
        "--dest",
        "org.halalos.Nothing",
    ]));
    let ask = |target: &str| {
        format!(
            "dbus-send --bus={} --print-reply --dest=org.freedesktop.DBus / \
             org.freedesktop.DBus.NameHasOwner string::1.0 2>&1",
            target
        )
    };
    wait_for("second client", || {
        Command::new("sh")
            .args(["-c", &ask(&address)])
            .output()
            .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).contains("boolean true"))
    });
    let env = [("DBUS_SYSTEM_BUS_ADDRESS", address.as_str())];
    let inside = ask("$DBUS_SYSTEM_BUS_ADDRESS");
    let (out, err) = sandboxed(&dir, &inside, &["location"], &env);
    assert!(out.contains("boolean false"), "{} {}", out, err);
    let (out, _) = sandboxed(&dir, "echo \"[$DBUS_SYSTEM_BUS_ADDRESS]\"", &[], &env);
    assert_eq!(out, "[]");
    let _ = fs::remove_dir_all(dir);
}
