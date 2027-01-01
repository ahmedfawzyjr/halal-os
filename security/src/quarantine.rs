//! Moves dangerous files out of reach.
//!
//! The scanner often runs as root on directories that other users write to.
//! Files are therefore opened through a chain of directories that contains no
//! links, and the file that is removed is the one that was read.

use crate::now_unix;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::ffi::{CString, OsStr};
use std::fs::{self, File};
use std::io::{Read, Seek, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuarantineRecord {
    pub id: String,
    pub original_path: String,
    pub sha256: String,
    pub reason: String,
    pub quarantined_unix: u64,
    pub size_bytes: usize,
    /// Permissions and owner, put back on restore.
    #[serde(default)]
    pub mode: Option<u32>,
    #[serde(default)]
    pub uid: Option<u32>,
    #[serde(default)]
    pub gid: Option<u32>,
}

/// An open regular file together with the directory it was found in.
pub struct SafeFile {
    dir: OwnedFd,
    name: CString,
    pub file: File,
    pub path: PathBuf,
}

fn errno(path: &Path) -> String {
    format!("{}: {}", path.display(), std::io::Error::last_os_error())
}

fn open_no_links(dir: Option<&OwnedFd>, path: &Path, flags: i32) -> Result<OwnedFd, String> {
    let c_path = CString::new(path.as_os_str().as_bytes()).map_err(|e| e.to_string())?;
    let mut how: libc::open_how = unsafe { std::mem::zeroed() };
    how.flags = (flags | libc::O_CLOEXEC) as u64;
    how.resolve = libc::RESOLVE_NO_SYMLINKS | libc::RESOLVE_NO_MAGICLINKS;
    let fd = unsafe {
        libc::syscall(
            libc::SYS_openat2,
            dir.map_or(libc::AT_FDCWD, |d| d.as_raw_fd()),
            c_path.as_ptr(),
            &how as *const libc::open_how,
            std::mem::size_of::<libc::open_how>(),
        )
    };
    if fd < 0 {
        return Err(errno(path));
    }
    Ok(unsafe { OwnedFd::from_raw_fd(fd as i32) })
}

impl SafeFile {
    /// Opens a regular file whose path has no symbolic link in any part.
    pub fn open(path: &Path) -> Result<Self, String> {
        let name = path
            .file_name()
            .ok_or_else(|| format!("{} is not a file", path.display()))?;
        let parent = match path.parent() {
            Some(p) if !p.as_os_str().is_empty() => p,
            _ => Path::new("."),
        };
        let dir = open_no_links(None, parent, libc::O_PATH | libc::O_DIRECTORY)?;
        // O_NONBLOCK: a named pipe must not stop the scanner.
        let fd = open_no_links(
            Some(&dir),
            Path::new(name),
            libc::O_RDONLY | libc::O_NONBLOCK | libc::O_NOCTTY,
        )
        .map_err(|e| format!("{} ({})", e, path.display()))?;
        let file = File::from(fd);
        if !file.metadata().map_err(|e| e.to_string())?.is_file() {
            return Err(format!("{} is not a regular file", path.display()));
        }
        Ok(Self {
            dir,
            name: CString::new(name.as_bytes()).map_err(|e| e.to_string())?,
            file,
            path: path.to_path_buf(),
        })
    }

    /// Resolves links in the directories above once. A link as the last part
    /// is refused, so only the named file itself can be removed.
    pub fn open_resolved(path: &Path) -> Result<Self, String> {
        let parent = match path.parent() {
            Some(p) if !p.as_os_str().is_empty() => p,
            _ => Path::new("."),
        };
        let real = parent
            .canonicalize()
            .map_err(|e| format!("{}: {}", path.display(), e))?
            .join(path.file_name().unwrap_or(OsStr::new("")));
        Self::open(&real)
    }

    pub fn sha256(&self) -> Result<String, String> {
        (&self.file).rewind().map_err(|e| e.to_string())?;
        copy_neutered(&self.file, std::io::sink()).map(|(_, digest, _)| digest)
    }

    pub fn read_start(&self, max: u64) -> Result<Vec<u8>, String> {
        let mut out = Vec::new();
        (&self.file)
            .take(max)
            .read_to_end(&mut out)
            .map_err(|e| format!("{}: {}", self.path.display(), e))?;
        Ok(out)
    }

    /// Deletes the directory entry if it still is the file that was opened.
    fn unlink(&self) -> Result<(), String> {
        let meta = self.file.metadata().map_err(|e| e.to_string())?;
        let mut now: libc::stat = unsafe { std::mem::zeroed() };
        let flags = libc::AT_SYMLINK_NOFOLLOW;
        let dir = self.dir.as_raw_fd();
        if unsafe { libc::fstatat(dir, self.name.as_ptr(), &mut now, flags) } < 0 {
            return Err(errno(&self.path));
        }
        if now.st_ino != meta.ino() || now.st_dev != meta.dev() {
            return Err(format!("{} was replaced meanwhile", self.path.display()));
        }
        if unsafe { libc::unlinkat(dir, self.name.as_ptr(), 0) } < 0 {
            return Err(errno(&self.path));
        }
        Ok(())
    }
}

/// Changed bytes cannot run or match another scanner by accident.
fn xor_neuter(bytes: &mut [u8]) {
    for b in bytes {
        *b ^= 0x5A;
    }
}

fn copy_neutered(mut from: impl Read, mut to: impl Write) -> Result<(u64, String, String), String> {
    let (mut before, mut after) = (Sha256::new(), Sha256::new());
    let mut buf = vec![0u8; 64 * 1024];
    let mut total = 0u64;
    loop {
        let n = from.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        before.update(&buf[..n]);
        xor_neuter(&mut buf[..n]);
        after.update(&buf[..n]);
        to.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        total += n as u64;
    }
    let hex = |h: Sha256| h.finalize().iter().map(|b| format!("{:02x}", b)).collect();
    Ok((total, hex(before), hex(after)))
}

fn index_path(qdir: &Path) -> PathBuf {
    qdir.join("quarantine_index.json")
}

fn blob_path(qdir: &Path, id: &str) -> PathBuf {
    qdir.join(format!("{}.qbin", id))
}

fn new_private_file(path: &Path) -> Result<File, String> {
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
        .map_err(|e| format!("{}: {}", path.display(), e))
}

fn load_index(qdir: &Path) -> Result<Vec<QuarantineRecord>, String> {
    match fs::read(index_path(qdir)) {
        Ok(raw) => serde_json::from_slice(&raw).map_err(|e| format!("Corrupt index: {}", e)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(e.to_string()),
    }
}

fn save_index(qdir: &Path, index: &[QuarantineRecord]) -> Result<(), String> {
    let tmp = qdir.join(format!(".index-{}", std::process::id()));
    let _ = fs::remove_file(&tmp);
    let data = serde_json::to_vec_pretty(index).map_err(|e| e.to_string())?;
    new_private_file(&tmp)?
        .write_all(&data)
        .map_err(|e| e.to_string())?;
    fs::rename(&tmp, index_path(qdir)).map_err(|e| e.to_string())
}

/// Serialises changes to the index between scanner processes.
fn lock(qdir: &Path) -> Result<File, String> {
    let f = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .mode(0o600)
        .open(qdir.join("lock"))
        .map_err(|e| e.to_string())?;
    f.lock().map_err(|e| e.to_string())?;
    Ok(f)
}

pub fn quarantine_list(qdir: &Path) -> Vec<QuarantineRecord> {
    load_index(qdir).unwrap_or_default()
}

pub fn quarantine_add(file: &Path, qdir: &Path, reason: &str) -> Result<QuarantineRecord, String> {
    quarantine_open(SafeFile::open_resolved(file)?, qdir, reason)
}

/// Quarantines a file that is already open, so that it is the scanned one.
pub fn quarantine_open(
    target: SafeFile,
    qdir: &Path,
    reason: &str,
) -> Result<QuarantineRecord, String> {
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(qdir)
        .map_err(|e| e.to_string())?;
    let _lock = lock(qdir)?;
    let mut index = load_index(qdir)?;
    let meta = target.file.metadata().map_err(|e| e.to_string())?;
    let incoming = qdir.join(format!(".incoming-{}", std::process::id()));
    let _ = fs::remove_file(&incoming);
    let mut out = new_private_file(&incoming)?;
    let copied = (&target.file)
        .rewind()
        .map_err(|e| e.to_string())
        .and_then(|_| copy_neutered(&target.file, &mut out))
        .and_then(|r| out.sync_all().map(|_| r).map_err(|e| e.to_string()));
    let (size, sha256, _) = match copied {
        Ok(r) => r,
        Err(e) => {
            let _ = fs::remove_file(&incoming);
            return Err(e);
        }
    };
    let now = now_unix();
    let base = format!("q-{}-{}", now, &sha256[..8]);
    let mut id = base.clone();
    let mut n = 1;
    while blob_path(qdir, &id).exists() {
        n += 1;
        id = format!("{}-{}", base, n);
    }
    let blob = blob_path(qdir, &id);
    fs::rename(&incoming, &blob).map_err(|e| e.to_string())?;
    let record = QuarantineRecord {
        id,
        original_path: target.path.to_string_lossy().to_string(),
        sha256,
        reason: reason.to_string(),
        quarantined_unix: now,
        size_bytes: size as usize,
        mode: Some(meta.mode() & 0o7777),
        uid: Some(meta.uid()),
        gid: Some(meta.gid()),
    };
    index.push(record.clone());
    // The record comes first: a crash then leaves a copy, not a lost file.
    save_index(qdir, &index)?;
    if let Err(e) = target.unlink() {
        index.pop();
        save_index(qdir, &index)?;
        let _ = fs::remove_file(&blob);
        return Err(format!("Remove original: {}", e));
    }
    Ok(record)
}

fn take_record(index: &mut Vec<QuarantineRecord>, id: &str) -> Result<QuarantineRecord, String> {
    index
        .iter()
        .position(|r| r.id == id)
        .map(|i| index.remove(i))
        .ok_or_else(|| format!("Quarantine ID '{}' not found", id))
}

pub fn quarantine_restore(id: &str, qdir: &Path) -> Result<String, String> {
    let _lock = lock(qdir)?;
    let mut index = load_index(qdir)?;
    let record = take_record(&mut index, id)?;
    let blob = blob_path(qdir, id);
    let stored = File::open(&blob).map_err(|e| format!("Read qbin: {}", e))?;
    let target = PathBuf::from(&record.original_path);
    if let Some(parent) = target.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
    }
    // Never over an existing file or through a link.
    let out = new_private_file(&target)?;
    let result = copy_neutered(stored, &out).and_then(|(_, _, restored)| {
        if restored != record.sha256 {
            return Err("Quarantine integrity mismatch (SHA-256 verification failed)".into());
        }
        if let (Some(uid), Some(gid)) = (record.uid, record.gid) {
            if unsafe { libc::geteuid() } == 0 {
                std::os::unix::fs::fchown(&out, Some(uid), Some(gid)).map_err(|e| e.to_string())?;
            }
        }
        let mode = record.mode.unwrap_or(0o600) & 0o777;
        out.set_permissions(fs::Permissions::from_mode(mode))
            .map_err(|e| e.to_string())
    });
    if let Err(e) = result {
        let _ = fs::remove_file(&target);
        return Err(e);
    }
    save_index(qdir, &index)?;
    let _ = fs::remove_file(&blob);
    Ok(record.original_path)
}

pub fn quarantine_purge(id: &str, qdir: &Path) -> Result<(), String> {
    let _lock = lock(qdir)?;
    let mut index = load_index(qdir)?;
    take_record(&mut index, id)?;
    match fs::remove_file(blob_path(qdir, id)) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.to_string()),
    }
    save_index(qdir, &index)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    #[test]
    fn links_are_never_followed_to_the_file_that_gets_removed() {
        let base = std::env::temp_dir()
            .canonicalize()
            .unwrap()
            .join(format!("halal-q-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(base.join("real")).unwrap();
        fs::write(base.join("real/victim"), "keep me").unwrap();
        symlink(base.join("real/victim"), base.join("link")).unwrap();
        symlink(base.join("real"), base.join("dir")).unwrap();
        let q = base.join("q");
        assert!(quarantine_add(&base.join("link"), &q, "x").is_err());
        assert!(SafeFile::open(&base.join("dir/victim")).is_err());
        assert!(base.join("real/victim").exists());

        // Replaced between scan and removal: the new file stays.
        let opened = SafeFile::open(&base.join("real/victim")).unwrap();
        fs::remove_file(base.join("real/victim")).unwrap();
        fs::write(base.join("real/victim"), "other").unwrap();
        fs::write(base.join("real/filler"), "x").unwrap();
        assert!(quarantine_open(opened, &q, "x").is_err());
        assert!(base.join("real/victim").exists());
        assert!(quarantine_list(&q).is_empty());

        // Restoring does not overwrite a file that appeared meanwhile.
        let rec = quarantine_add(&base.join("real/victim"), &q, "x").unwrap();
        fs::write(base.join("real/victim"), "new").unwrap();
        assert!(quarantine_restore(&rec.id, &q).is_err());
        assert_eq!(fs::read_to_string(base.join("real/victim")).unwrap(), "new");
        assert_eq!(quarantine_list(&q).len(), 1);
        let _ = fs::remove_dir_all(&base);
    }
}
