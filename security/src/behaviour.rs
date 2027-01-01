//! Looks for dangerous behaviour instead of known files.
//!
//! `analyze_processes` judges the running processes. `RansomwareGuard`
//! watches which process writes which file, and stops a process that turns
//! many files into random-looking data within seconds.

use crate::procfs::{is_temp_path, process, Connection, Process};
use serde::Serialize;
use std::collections::{HashMap, HashSet, VecDeque};
use std::ffi::CString;
use std::fs::{self, File};
use std::io::{self, Read};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Severity {
    Low,
    Medium,
    High,
}

#[derive(Debug, Clone, Serialize)]
pub struct BehaviourFinding {
    pub severity: Severity,
    pub kind: &'static str,
    pub process: Process,
    pub detail: String,
}

/// Rules, from strongest to weakest sign:
/// - HIGH: runs from memory or from a deleted file in a temporary directory,
///   has a connection while running from there, or uses a kernel thread's name.
/// - MEDIUM: runs from a temporary directory.
/// - LOW: its program was removed or updated since it started.
pub fn analyze_processes(
    processes: &[Process],
    connections: &[Connection],
) -> Vec<BehaviourFinding> {
    let mut out = Vec::new();
    for p in processes.iter().filter(|p| !p.exe.is_empty()) {
        let mut add = |severity, kind, detail: String| {
            out.push(BehaviourFinding {
                severity,
                kind,
                process: p.clone(),
                detail,
            })
        };
        // Running AppImages are mounted there.
        let temp = is_temp_path(&p.exe) && !p.exe.starts_with("/tmp/.mount_");
        let deleted = p.exe.ends_with(" (deleted)");
        if p.exe.starts_with("/memfd:") {
            add(
                Severity::High,
                "runs-from-memory",
                "The program exists only in memory".into(),
            );
        } else if deleted && temp {
            add(
                Severity::High,
                "deleted-temporary-program",
                format!("Runs {}, which hides it from file scans", p.exe),
            );
        } else if deleted {
            add(
                Severity::Low,
                "deleted-program",
                "The program was removed or updated while running".into(),
            );
        } else if temp {
            add(
                Severity::Medium,
                "temporary-program",
                format!("Runs from a temporary directory: {}", p.exe),
            );
        }
        if p.name.starts_with("kworker") || p.name.starts_with("ksoftirqd") {
            add(
                Severity::High,
                "fake-kernel-thread",
                format!("Uses a kernel thread's name but runs {}", p.exe),
            );
        }
        if temp {
            let peers: Vec<String> = connections
                .iter()
                .filter(|c| c.socket.is_connected())
                .filter(|c| c.process.as_ref().is_some_and(|o| o.pid == p.pid))
                .map(|c| format!("{}:{}", c.socket.remote_ip, c.socket.remote_port))
                .collect();
            if !peers.is_empty() {
                add(
                    Severity::High,
                    "temporary-program-with-network",
                    format!("Runs {} and is connected to {}", p.exe, peers.join(", ")),
                );
            }
        }
    }
    out.sort_by_key(|f| std::cmp::Reverse(f.severity));
    out
}

/// Shannon entropy in bits per byte: about 4.5 for text, 8 for random data.
pub fn entropy(data: &[u8]) -> f64 {
    let mut counts = [0usize; 256];
    for b in data {
        counts[*b as usize] += 1;
    }
    let total = data.len() as f64;
    counts
        .iter()
        .filter(|c| **c > 0)
        .map(|c| {
            let p = *c as f64 / total;
            -p * p.log2()
        })
        .sum()
}

/// Compressed formats look random too, but start with a known signature.
const COMPRESSED: &[&[u8]] = &[
    b"PK\x03\x04",
    b"\x1f\x8b",
    b"\xff\xd8\xff",
    b"\x89PNG",
    b"GIF8",
    b"RIFF",
    b"OggS",
    b"ID3",
    b"fLaC",
    b"%PDF",
    b"\xfd7zXZ",
    b"\x28\xb5\x2f\xfd",
    b"7z\xbc\xaf",
    b"Rar!",
    b"BZh",
    b"\x1a\x45\xdf\xa3",
    b"wOF2",
];

/// True if the content looks encrypted. Small samples of random data have
/// lower measured entropy, hence two thresholds.
pub fn looks_encrypted(data: &[u8]) -> bool {
    if data.len() < 512
        || COMPRESSED.iter().any(|m| data.starts_with(m))
        || data.get(4..8) == Some(b"ftyp")
    {
        return false;
    }
    entropy(data) >= if data.len() < 4096 { 7.2 } else { 7.8 }
}

#[derive(Debug, Clone)]
pub struct GuardLimits {
    /// Encrypted-looking files that one process may write in `window`.
    pub files: usize,
    pub window: Duration,
}

impl Default for GuardLimits {
    fn default() -> Self {
        Self {
            files: 20,
            window: Duration::from_secs(10),
        }
    }
}

/// Counts suspicious files for each process.
pub struct Tracker {
    limits: GuardLimits,
    writes: HashMap<i32, VecDeque<(Instant, PathBuf)>>,
}

impl Tracker {
    pub fn new(limits: GuardLimits) -> Self {
        Self {
            limits,
            writes: HashMap::new(),
        }
    }

    /// Returns the files if this write takes the process over the limit.
    fn count(&mut self, pid: i32, path: &Path, now: Instant) -> Option<Vec<PathBuf>> {
        let window = self.limits.window;
        let list = self.writes.entry(pid).or_default();
        while list
            .front()
            .is_some_and(|(t, _)| now.duration_since(*t) > window)
        {
            list.pop_front();
        }
        list.push_back((now, path.to_path_buf()));
        let distinct: HashSet<&PathBuf> = list.iter().map(|(_, p)| p).collect();
        if distinct.len() < self.limits.files {
            return None;
        }
        let files = distinct.into_iter().cloned().collect();
        self.writes.remove(&pid);
        Some(files)
    }

    /// Records a write by `pid`. A parent is also counted, because a script
    /// may start a new program for every file. Returns whom to stop.
    pub fn record(
        &mut self,
        pid: i32,
        parent: Option<i32>,
        path: &Path,
        now: Instant,
    ) -> Option<(i32, Vec<PathBuf>)> {
        let parent = parent.filter(|p| *p > 1);
        if let Some(files) = self.count(pid, path, now) {
            if let Some(p) = parent {
                self.writes.remove(&p);
            }
            return Some((pid, files));
        }
        let p = parent?;
        self.count(p, path, now).map(|files| (p, files))
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct GuardAlert {
    pub severity: Severity,
    pub kind: &'static str,
    pub pid: i32,
    pub process: Option<Process>,
    pub files: Vec<PathBuf>,
    /// `stopped`, `killed`, or why neither worked.
    pub action: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuardAction {
    Report,
    /// SIGSTOP. The user can let the process go on with SIGCONT.
    Stop,
    Kill,
}

/// Sends a signal through a process handle, which cannot hit a different
/// process that got the same number. The program is compared after the handle
/// is open for the same reason.
fn signal(pid: i32, expected_exe: &str, sig: i32) -> Result<(), String> {
    let fd = unsafe { libc::syscall(libc::SYS_pidfd_open, pid, 0) };
    if fd < 0 {
        return Err(io::Error::last_os_error().to_string());
    }
    let fd = unsafe { OwnedFd::from_raw_fd(fd as i32) };
    if process(pid).is_none_or(|p| p.exe != expected_exe) {
        return Err("the process has ended".into());
    }
    let r = unsafe {
        libc::syscall(
            libc::SYS_pidfd_send_signal,
            fd.as_raw_fd(),
            sig,
            std::ptr::null::<libc::siginfo_t>(),
            0,
        )
    };
    if r < 0 {
        return Err(io::Error::last_os_error().to_string());
    }
    Ok(())
}

/// Programs keep their caches, compressed or encrypted, in hidden folders. A
/// browser fills those with hundreds of random-looking files within seconds.
fn is_document(root: &Path, path: &Path) -> bool {
    path.strip_prefix(root).is_ok_and(|rest| {
        !rest
            .components()
            .any(|c| c.as_os_str().as_bytes().starts_with(b"."))
    })
}

/// Uses fanotify, which reports the writing process and needs root.
pub struct RansomwareGuard {
    fd: OwnedFd,
    roots: Vec<PathBuf>,
    tracker: Tracker,
    action: GuardAction,
}

const SAMPLE: u64 = 64 * 1024;

impl RansomwareGuard {
    pub fn new(
        roots: &[PathBuf],
        limits: GuardLimits,
        action: GuardAction,
    ) -> Result<Self, String> {
        let fd = unsafe {
            libc::fanotify_init(
                libc::FAN_CLASS_NOTIF | libc::FAN_CLOEXEC | libc::FAN_NONBLOCK,
                (libc::O_RDONLY | libc::O_LARGEFILE | libc::O_CLOEXEC | libc::O_NONBLOCK) as u32,
            )
        };
        if fd < 0 {
            return Err(format!(
                "fanotify (needs root): {}",
                io::Error::last_os_error()
            ));
        }
        let fd = unsafe { OwnedFd::from_raw_fd(fd) };
        let mut real = Vec::new();
        for root in roots {
            let root = root
                .canonicalize()
                .map_err(|e| format!("{}: {}", root.display(), e))?;
            let c = CString::new(root.as_os_str().as_bytes()).map_err(|e| e.to_string())?;
            let r = unsafe {
                libc::fanotify_mark(
                    fd.as_raw_fd(),
                    libc::FAN_MARK_ADD | libc::FAN_MARK_FILESYSTEM,
                    libc::FAN_CLOSE_WRITE,
                    libc::AT_FDCWD,
                    c.as_ptr(),
                )
            };
            if r < 0 {
                return Err(format!(
                    "Cannot guard {}: {}",
                    root.display(),
                    io::Error::last_os_error()
                ));
            }
            real.push(root);
        }
        Ok(Self {
            fd,
            roots: real,
            tracker: Tracker::new(limits),
            action,
        })
    }

    fn respond(&self, pid: i32, files: Vec<PathBuf>) -> GuardAlert {
        let who = process(pid);
        let me = std::process::id() as i32;
        let action = match (&who, self.action) {
            (_, GuardAction::Report) => "reported".to_string(),
            (None, _) => "the process has ended".to_string(),
            (Some(p), _) if pid == me || p.exe.is_empty() => "not touched".to_string(),
            (Some(p), act) => {
                let (sig, done) = match act {
                    GuardAction::Kill => (libc::SIGKILL, "killed"),
                    _ => (libc::SIGSTOP, "stopped"),
                };
                match signal(pid, &p.exe, sig) {
                    Ok(()) => done.to_string(),
                    Err(e) => format!("could not be stopped: {}", e),
                }
            }
        };
        GuardAlert {
            severity: Severity::High,
            kind: "mass-encryption",
            pid,
            process: who,
            files,
            action,
        }
    }

    pub fn wait(&mut self, timeout: Duration) -> Result<Vec<GuardAlert>, String> {
        let mut poll = libc::pollfd {
            fd: self.fd.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        let ms = timeout.as_millis().min(i32::MAX as u128) as i32;
        if unsafe { libc::poll(&mut poll, 1, ms) } <= 0 {
            return Ok(Vec::new());
        }
        let mut buf = vec![0u8; 32 * 1024];
        let n = unsafe { libc::read(self.fd.as_raw_fd(), buf.as_mut_ptr().cast(), buf.len()) };
        if n < 0 {
            return Err(io::Error::last_os_error().to_string());
        }
        let mut alerts = Vec::new();
        let mut rest = &buf[..n as usize];
        const HEAD: usize = std::mem::size_of::<libc::fanotify_event_metadata>();
        while rest.len() >= HEAD {
            let event: libc::fanotify_event_metadata =
                unsafe { std::ptr::read_unaligned(rest.as_ptr().cast()) };
            let len = (event.event_len as usize).clamp(HEAD, rest.len());
            rest = &rest[len..];
            if event.fd < 0 {
                continue;
            }
            let file = unsafe { File::from_raw_fd(event.fd) };
            if event.pid == std::process::id() as i32 {
                continue;
            }
            // Asked for at once, because a helper process ends quickly.
            let parent = process(event.pid).map(|p| p.parent);
            let Ok(path) = fs::read_link(format!("/proc/self/fd/{}", file.as_raw_fd())) else {
                continue;
            };
            if !self.roots.iter().any(|r| is_document(r, &path)) {
                continue;
            }
            let mut data = Vec::new();
            if file.take(SAMPLE).read_to_end(&mut data).is_err() || !looks_encrypted(&data) {
                continue;
            }
            let over = self
                .tracker
                .record(event.pid, parent, &path, Instant::now());
            if let Some((pid, files)) = over {
                alerts.push(self.respond(pid, files));
            }
        }
        Ok(alerts)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn random(n: usize) -> Vec<u8> {
        let mut v = vec![0u8; n];
        File::open("/dev/urandom")
            .unwrap()
            .read_exact(&mut v)
            .unwrap();
        v
    }

    #[test]
    fn encrypted_data_is_told_apart_from_text_and_archives() {
        for n in [512, 1024, 4096, 65536] {
            assert!(looks_encrypted(&random(n)), "{}", n);
        }
        assert!(!looks_encrypted(
            &"In the name of God ".repeat(200).into_bytes()
        ));
        let mut zip = b"PK\x03\x04".to_vec();
        zip.extend(random(5000));
        assert!(!looks_encrypted(&zip));
        assert!(!looks_encrypted(
            &fs::read("/proc/self/exe").unwrap()[..65536]
        ));
    }

    #[test]
    fn tracker_counts_distinct_files_in_the_window() {
        let limits = GuardLimits {
            files: 3,
            window: Duration::from_secs(10),
        };
        let mut t = Tracker::new(limits);
        let start = Instant::now();
        let at = |s| start + Duration::from_secs(s);
        let file = |n: &str| PathBuf::from(format!("/d/{}", n));
        // The same file again and again is a database, not ransomware.
        for s in 0..9 {
            assert!(t.record(50, None, &file("db"), at(s)).is_none());
        }
        // Slow writes fall out of the window.
        for s in [20, 40, 60, 80] {
            assert!(t.record(51, None, &file(&s.to_string()), at(s)).is_none());
        }
        // One helper process per file: the parent is the culprit.
        assert!(t.record(61, Some(60), &file("a"), at(100)).is_none());
        assert!(t.record(62, Some(60), &file("b"), at(101)).is_none());
        let (pid, files) = t.record(63, Some(60), &file("c"), at(102)).unwrap();
        assert_eq!((pid, files.len()), (60, 3));
        // PID 1 is never blamed for orphans.
        for n in ["a", "b", "c", "d"] {
            assert!(t
                .record(
                    70 + n.len() as i32 * n.as_bytes()[0] as i32,
                    Some(1),
                    &file(n),
                    at(200)
                )
                .is_none());
        }
    }

    #[test]
    fn process_rules_use_path_and_name() {
        let p = |pid, name: &str, exe: &str| Process {
            pid,
            parent: 1,
            uid: 1000,
            name: name.into(),
            exe: exe.into(),
        };
        let found = analyze_processes(
            &[
                p(1, "ok", "/usr/bin/ok"),
                p(2, "a", "/tmp/a (deleted)"),
                p(3, "b", "/usr/bin/b (deleted)"),
                p(4, "kworker/0:1", "/home/u/x"),
                p(5, "c", "/memfd:x (deleted)"),
                p(6, "App", "/tmp/.mount_App123/app"),
                p(7, "kworker/0:2", ""),
            ],
            &[],
        );
        let kind = |pid| {
            found
                .iter()
                .find(|f| f.process.pid == pid)
                .map(|f| (f.kind, f.severity))
        };
        assert_eq!(kind(1), None);
        assert_eq!(kind(2), Some(("deleted-temporary-program", Severity::High)));
        assert_eq!(kind(3), Some(("deleted-program", Severity::Low)));
        assert_eq!(kind(4), Some(("fake-kernel-thread", Severity::High)));
        assert_eq!(kind(5), Some(("runs-from-memory", Severity::High)));
        assert_eq!(kind(6), None);
        assert_eq!(kind(7), None);
    }
}
