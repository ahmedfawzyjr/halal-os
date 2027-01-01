//! Security keys, fingerprints and live sessions, with stand-ins for the
//! hardware. Signatures are checked by the real libfido2 tools.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const BIN: &str = env!("CARGO_BIN_EXE_halaldm");

struct Env {
    dir: PathBuf,
}

fn text(o: &Output) -> String {
    let all = [&o.stdout[..], &o.stderr[..]].concat();
    String::from_utf8_lossy(&all).trim().to_string()
}

impl Env {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("halaldm-{}-{}", name, std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("bin")).unwrap();
        Self { dir }
    }

    fn tool(&self, name: &str, script: &str) {
        let path = self.dir.join("bin").join(name);
        let text = self.dir.join("script");
        fs::write(&text, format!("#!/bin/sh\n{}\n", script)).unwrap();
        fs::set_permissions(&text, fs::Permissions::from_mode(0o755)).unwrap();
        // A program cannot start while any process has it open for writing, and
        // other tests here fork at any time. So another process writes it.
        let copied = Command::new("cp").arg(&text).arg(&path).status();
        assert!(copied.unwrap().success());
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut c = Command::new(BIN);
        c.args(args)
            .arg("--tools-dir")
            .arg(self.dir.join("bin"))
            .arg("--keys-db")
            .arg(self.dir.join("keys.json"))
            .env("SOFT_KEY", self.dir.join("key.pem"));
        c
    }

    fn run(&self, args: &[&str]) -> Output {
        self.command(args).output().unwrap()
    }

    /// A key that is a program. `-V` goes to the real tools.
    fn soft_key(&self) {
        let python = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/soft_authenticator.py");
        self.tool(
            "fido2-token",
            "echo '/dev/hidraw7: vendor=0x1050, product=0x0407 (Yubico YubiKey OTP+FIDO+CCID)'",
        );
        for (tool, make, word) in [
            ("fido2-cred", "-M", "cred"),
            ("fido2-assert", "-G", "assert"),
        ] {
            self.tool(
                tool,
                &format!(
                    "if [ \"$1\" = {} ]; then exec python3 {} {}; fi\nexec /usr/bin/{} \"$@\"",
                    make,
                    python.display(),
                    word,
                    tool
                ),
            );
        }
    }
}

impl Drop for Env {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn security_key_is_enrolled_and_its_signature_checked() {
    for p in [
        "/usr/bin/fido2-assert",
        "/usr/bin/openssl",
        "/usr/bin/python3",
    ] {
        if !Path::new(p).exists() {
            eprintln!(
                "SKIPPED security_key_is_enrolled_and_its_signature_checked: no {}",
                p
            );
            return;
        }
    }
    let e = Env::new("fido");
    e.soft_key();
    let verify = || e.run(&["--fido-verify", "maryam"]);
    assert!(!verify().status.success());
    let o = e.run(&["--fido-enroll", "maryam", "--label", "blue key"]);
    assert!(o.status.success(), "{}", text(&o));
    let o = verify();
    assert!(
        text(&o).contains("'blue key' confirmed 'maryam'"),
        "{}",
        text(&o)
    );
    // Enrolled for one user only.
    assert!(!e.run(&["--fido-verify", "bilal"]).status.success());

    let with = |k: &str, v: &str| {
        let mut c = e.command(&["--fido-verify", "maryam"]);
        c.env(k, v).output().unwrap()
    };
    // Nobody touched the key; an old answer; another key.
    for (k, v) in [("SOFT_TOUCH", "0"), ("SOFT_REPLAY", "1")] {
        let o = with(k, v);
        assert!(
            !o.status.success() && text(&o).contains("FIDO_ERR"),
            "{}",
            text(&o)
        );
    }
    let other = e.dir.join("other.pem");
    let made = Command::new("openssl")
        .args([
            "genpkey",
            "-algorithm",
            "EC",
            "-pkeyopt",
            "ec_paramgen_curve:P-256",
            "-out",
        ])
        .arg(&other)
        .output()
        .unwrap();
    assert!(made.status.success());
    assert!(!with("SOFT_KEY", other.to_str().unwrap()).status.success());

    // As PAM runs it.
    let pam = |user: &str, kind: &str, more: &[&str]| {
        let mut c = e.command(&[&["--pam-check", "fido2"], more].concat());
        c.env("PAM_USER", user).env("PAM_TYPE", kind);
        c.output().unwrap().status.success()
    };
    assert!(pam("maryam", "auth", &[]));
    assert!(!pam("bilal", "auth", &[]));
    assert!(pam("bilal", "auth", &["--if-enrolled"]));
    assert!(!pam("maryam", "open_session", &[]));
    e.tool("fido2-token", "true");
    assert!(!pam("maryam", "auth", &["--if-enrolled"]));

    // A key list that others can change, or a damaged one, lets nobody in.
    let db = e.dir.join("keys.json");
    fs::set_permissions(&db, fs::Permissions::from_mode(0o666)).unwrap();
    assert!(!pam("bilal", "auth", &["--if-enrolled"]));
    fs::set_permissions(&db, fs::Permissions::from_mode(0o600)).unwrap();
    fs::write(&db, "{").unwrap();
    assert!(!pam("bilal", "auth", &["--if-enrolled"]));
}

#[test]
fn nothing_passes_without_hardware_or_tools() {
    let e = Env::new("missing");
    for command in ["--fido-enroll", "--fido-verify", "--fingerprint-verify"] {
        assert!(!e.run(&[command, "maryam"]).status.success());
    }
    e.tool("fido2-token", "true");
    let o = e.run(&["--fido-enroll", "maryam"]);
    assert!(text(&o).contains("No security key is connected"));
}

#[test]
fn only_a_matching_finger_passes() {
    let e = Env::new("finger");
    let check = |script: &str| {
        e.tool("fprintd-verify", script);
        e.run(&["--fingerprint-verify", "maryam"]).status.success()
    };
    assert!(check(
        "test \"$1\" = maryam && echo 'Verify result: verify-match (done)'"
    ));
    assert!(!check("echo 'Verify result: verify-no-match (done)'"));
    assert!(!check("echo 'Verify result: verify-match (done)'; exit 1"));
    assert!(!check("echo 'Verifying: right-index-finger'"));
    assert!(!check("echo 'No devices available'; exit 1"));
    assert!(!e.run(&["--fingerprint-verify", "--help"]).status.success());
}

#[test]
fn running_sessions_are_listed_and_switched() {
    let e = Env::new("logind");
    let log = e.dir.join("log");
    e.tool(
        "loginctl",
        &format!(
            "case \"$1 $2\" in\n\
             'list-sessions --no-legend') echo ' c1 112 lightdm seat0 tty7'; echo '3 1000 ali seat0 tty8'; echo '5 1001 maryam seat0 tty9';;\n\
             'show-session c1') printf 'Name=lightdm\\nClass=greeter\\nSeat=seat0\\n';;\n\
             'show-session 3') printf 'Name=ali\\nClass=user\\nSeat=seat0\\nActive=yes\\nType=x11\\n';;\n\
             'show-session 5') printf 'Name=maryam\\nClass=user\\nSeat=seat0\\nActive=no\\nType=x11\\n';;\n\
             *) echo \"$@\" >> {};; esac",
            log.display()
        ),
    );
    let o = e.run(&["--live-sessions"]);
    let list: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(list.as_array().unwrap().len(), 2);
    assert_eq!(list[0]["active"], true);
    assert!(e.run(&["--switch-to", "maryam"]).status.success());
    assert!(!e.run(&["--switch-to", "bilal"]).status.success());
    assert!(e.run(&["--lock"]).status.success());
    assert_eq!(
        fs::read_to_string(&log).unwrap(),
        "activate 5\nlock-sessions\n"
    );
}
