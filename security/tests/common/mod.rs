#![allow(dead_code)]
use serde_json::Value;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

pub const BIN: &str = env!("CARGO_BIN_EXE_halal-security");

pub struct Dir(pub PathBuf);

impl Dir {
    pub fn new(name: &str) -> Self {
        // Not the short form, so that tests see the same paths as the program.
        let base = std::env::temp_dir().canonicalize().unwrap();
        let dir = base.join(format!("halal-sec-{}-{}", name, std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).unwrap();
        Self(dir)
    }

    pub fn path(&self, name: &str) -> String {
        self.0.join(name).to_str().unwrap().to_string()
    }

    pub fn write(&self, name: &str, data: impl AsRef<[u8]>) -> String {
        fs::write(self.0.join(name), data).unwrap();
        self.path(name)
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A child that does not outlive a failed test.
pub struct Running(pub Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

pub fn run(args: &[&str]) -> Output {
    Command::new(BIN).args(args).output().unwrap()
}

pub fn ok(args: &[&str]) -> String {
    let out = run(args);
    assert!(out.status.success(), "{:?}: {}", args, errors(&out));
    text(&out)
}

pub fn text(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).trim().to_string()
}

pub fn errors(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).trim().to_string()
}

pub fn json(text: &str) -> Value {
    serde_json::from_str(text).unwrap_or_else(|e| panic!("{}: {}", e, text))
}

/// Starts the program with its output in a file.
pub fn start(args: &[&str], out: &str) -> Running {
    let file = fs::File::create(out).unwrap();
    Running(
        Command::new(BIN)
            .args(args)
            .stdout(file.try_clone().unwrap())
            .stderr(Stdio::from(file))
            .spawn()
            .unwrap(),
    )
}

pub fn wait_for(what: &str, mut ready: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(15);
    while !ready() {
        assert!(Instant::now() < end, "timeout: {}", what);
        std::thread::sleep(Duration::from_millis(20));
    }
}

pub fn contains(file: &str, needle: &str) -> bool {
    fs::read_to_string(file).is_ok_and(|t| t.contains(needle))
}

pub fn is_root() -> bool {
    unsafe { libc::geteuid() == 0 }
}

pub fn installed(program: &str) -> bool {
    std::env::var("PATH")
        .unwrap()
        .split(':')
        .any(|d| Path::new(d).join(program).exists())
}

/// Visible in `cargo test -- --nocapture` and in the CI log of a failure.
pub fn skip(test: &str, why: &str) {
    eprintln!("SKIPPED {}: {}", test, why);
}

/// Runs a shell script in its own network and mount namespace, with cgroup v2
/// where a pure v2 system has it. `None` if that is not possible here.
pub fn isolated(test: &str, script: &str) -> Option<Output> {
    for p in ["nft", "ip", "python3", "unshare"] {
        if !installed(p) {
            skip(test, &format!("{} is not installed", p));
            return None;
        }
    }
    if !is_root() {
        skip(test, "needs root");
        return None;
    }
    let setup = "set -e; ip link set lo up; \
        if [ \"$(stat -fc %T /sys/fs/cgroup)\" != cgroup2fs ]; then \
        umount /sys/fs/cgroup/unified 2>/dev/null || true; \
        mount -t cgroup2 cgroup2 /sys/fs/cgroup || exit 99; fi; \
        nft list tables || exit 99; \
        serve() { python3 -c 'import socket,sys\n\
s=socket.create_server((sys.argv[1],int(sys.argv[2])))\n\
while True:\n c,_=s.accept(); c.sendall(b\"hello\\n\"); c.close()' $1 $2 & SERVERS=\"$SERVERS $!\"; }; \
        trap 'kill $SERVERS 2>/dev/null' EXIT; ";
    let out = Command::new("unshare")
        .args(["-nm", "bash", "-c", &format!("{}{}", setup, script)])
        .env("SEC", BIN)
        .output()
        .unwrap();
    if out.status.code() == Some(99) {
        skip(test, &format!("no cgroup v2 or nftables: {}", errors(&out)));
        return None;
    }
    Some(out)
}

pub const EICAR: [&str; 2] = [
    r"X5O!P%@AP[4\PZX54(P^)7CC)7}$EICAR-STANDARD",
    "-ANTIVIRUS-TEST-FILE!$H+H*",
];
