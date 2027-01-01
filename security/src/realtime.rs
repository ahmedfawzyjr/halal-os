//! Scans files the moment they are written or moved into a watched folder,
//! using inotify, and quarantines confirmed threats.

use crate::quarantine::{quarantine_open, SafeFile};
use crate::{scan_file, ScanFinding, YaraRule};
use serde::Serialize;
use std::collections::HashMap;
use std::ffi::{CString, OsStr};
use std::fs;
use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// How to react to findings.
pub struct Response {
    /// `None` only reports.
    pub quarantine_dir: Option<PathBuf>,
    /// Also quarantine files that only matched a heuristic rule.
    pub quarantine_heuristic: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Alert {
    pub source: &'static str,
    #[serde(flatten)]
    pub finding: ScanFinding,
    pub quarantine_id: Option<String>,
    /// Why a file that should have been quarantined was not.
    pub error: Option<String>,
}

/// Scans one file and responds. The file that is scanned is the one that gets
/// quarantined, even if the path changes meanwhile.
pub fn inspect(
    path: &Path,
    rules: &[YaraRule],
    response: &Response,
    source: &'static str,
) -> Result<Vec<Alert>, String> {
    let file = SafeFile::open(path)?;
    let findings = scan_file(&file, rules)?;
    let act = findings
        .iter()
        .any(|f| f.confirmed || response.quarantine_heuristic);
    let (mut id, mut error) = (None, None);
    if let (true, Some(qdir)) = (act, &response.quarantine_dir) {
        let reason: Vec<&str> = findings.iter().map(|f| f.rule.as_str()).collect();
        match quarantine_open(file, qdir, &reason.join(", ")) {
            Ok(r) => id = Some(r.id),
            Err(e) => error = Some(e),
        }
    }
    Ok(findings
        .into_iter()
        .map(|finding| Alert {
            source,
            finding,
            quarantine_id: id.clone(),
            error: error.clone(),
        })
        .collect())
}

/// Scans every file below a directory without following links.
pub fn inspect_tree(
    dir: &Path,
    rules: &[YaraRule],
    response: &Response,
    source: &'static str,
) -> (usize, Vec<Alert>) {
    let (mut scanned, mut alerts) = (0, Vec::new());
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in fs::read_dir(&d).into_iter().flatten().flatten() {
            match e.file_type() {
                Ok(t) if t.is_dir() => stack.push(e.path()),
                Ok(t) if t.is_file() => {
                    scanned += 1;
                    match inspect(&e.path(), rules, response, source) {
                        Ok(a) => alerts.extend(a),
                        Err(err) => eprintln!("[halalguard] not scanned: {}", err),
                    }
                }
                _ => {}
            }
        }
    }
    (scanned, alerts)
}

const EVENTS: u32 = libc::IN_CLOSE_WRITE | libc::IN_MOVED_TO | libc::IN_CREATE;

pub struct Watcher {
    fd: OwnedFd,
    dirs: HashMap<i32, PathBuf>,
    /// Not watched, because writing there would trigger ourselves.
    exclude: Option<PathBuf>,
}

/// What one round of events asks for.
pub enum Work {
    File(PathBuf),
    /// Events were lost, so everything has to be scanned again.
    RescanAll,
}

impl Watcher {
    pub fn new(roots: &[PathBuf], exclude: Option<PathBuf>) -> Result<Self, String> {
        let fd = unsafe { libc::inotify_init1(libc::IN_CLOEXEC | libc::IN_NONBLOCK) };
        if fd < 0 {
            return Err(format!("inotify: {}", io::Error::last_os_error()));
        }
        let mut w = Self {
            fd: unsafe { OwnedFd::from_raw_fd(fd) },
            dirs: HashMap::new(),
            exclude,
        };
        for root in roots {
            let root = root
                .canonicalize()
                .map_err(|e| format!("{}: {}", root.display(), e))?;
            w.add_tree(&root, &mut Vec::new())?;
        }
        Ok(w)
    }

    fn add(&mut self, dir: &Path) -> Result<(), String> {
        let c = CString::new(dir.as_os_str().as_bytes()).map_err(|e| e.to_string())?;
        let mask = EVENTS | libc::IN_ONLYDIR | libc::IN_DONT_FOLLOW;
        let wd = unsafe { libc::inotify_add_watch(self.fd.as_raw_fd(), c.as_ptr(), mask) };
        if wd < 0 {
            let e = io::Error::last_os_error();
            let hint = if e.raw_os_error() == Some(libc::ENOSPC) {
                " (raise fs.inotify.max_user_watches)"
            } else {
                ""
            };
            return Err(format!("Cannot watch {}: {}{}", dir.display(), e, hint));
        }
        self.dirs.insert(wd, dir.to_path_buf());
        Ok(())
    }

    /// Watches a directory tree. Files already in it are added to `found`,
    /// because they may have arrived before the watch did.
    fn add_tree(&mut self, dir: &Path, found: &mut Vec<Work>) -> Result<(), String> {
        if self.exclude.as_deref().is_some_and(|x| dir.starts_with(x)) {
            return Ok(());
        }
        self.add(dir)?;
        for e in fs::read_dir(dir).into_iter().flatten().flatten() {
            match e.file_type() {
                Ok(t) if t.is_dir() => self.add_tree(&e.path(), found)?,
                Ok(t) if t.is_file() => found.push(Work::File(e.path())),
                _ => {}
            }
        }
        Ok(())
    }

    /// Waits up to `timeout` for changes.
    pub fn wait(&mut self, timeout: Duration) -> Result<Vec<Work>, String> {
        let mut poll = libc::pollfd {
            fd: self.fd.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        let ms = timeout.as_millis().min(i32::MAX as u128) as i32;
        if unsafe { libc::poll(&mut poll, 1, ms) } <= 0 {
            return Ok(Vec::new());
        }
        let mut buf = vec![0u8; 64 * 1024];
        let n = unsafe { libc::read(self.fd.as_raw_fd(), buf.as_mut_ptr().cast(), buf.len()) };
        if n < 0 {
            return Err(io::Error::last_os_error().to_string());
        }
        let mut work = Vec::new();
        let mut rest = &buf[..n as usize];
        const HEAD: usize = std::mem::size_of::<libc::inotify_event>();
        while rest.len() >= HEAD {
            let event: libc::inotify_event =
                unsafe { std::ptr::read_unaligned(rest.as_ptr().cast()) };
            let end = HEAD + event.len as usize;
            let name = rest[HEAD..end].split(|b| *b == 0).next().unwrap_or(&[]);
            rest = &rest[end..];
            if event.mask & libc::IN_Q_OVERFLOW != 0 {
                work.push(Work::RescanAll);
                continue;
            }
            if event.mask & libc::IN_IGNORED != 0 {
                self.dirs.remove(&event.wd);
                continue;
            }
            let Some(dir) = self.dirs.get(&event.wd) else {
                continue;
            };
            let path = dir.join(OsStr::from_bytes(name));
            if event.mask & libc::IN_ISDIR != 0 {
                // It may be gone again already, which is not an error.
                if let Err(e) = self.add_tree(&path, &mut work) {
                    if path.exists() {
                        return Err(e);
                    }
                }
            } else if event.mask & (libc::IN_CLOSE_WRITE | libc::IN_MOVED_TO) != 0 {
                work.push(Work::File(path));
            }
        }
        Ok(work)
    }

    pub fn watched(&self) -> usize {
        self.dirs.len()
    }
}
