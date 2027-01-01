//! An unlocked vault: encrypted chunks, metadata and the history of files.
//!
//! Chunks are never changed in place. A changed file refers to new chunks, and
//! its former chunks stay as an older version until that version is dropped.

use crate::{
    constant_time_eq, decrypt_chunk, encrypt_chunk, hex_encode, sha256_hex, AmanahVault, ChunkRef,
    HmacSha256, VaultEntry, VaultMeta, CHUNK_SIZE,
};
use flate2::read::GzDecoder;
use hmac::Mac;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::Path;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const DEFAULT_KEEP_VERSIONS: usize = 20;
const LOCK_WAIT: Duration = Duration::from_secs(5);

/// Former content of a file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FileVersion {
    pub number: u64,
    /// When this content was written.
    pub modified_unix: u64,
    pub original_size: usize,
    pub cipher: String,
    pub chunks: Vec<ChunkRef>,
    #[serde(default)]
    pub compressed: bool,
}

pub fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Replaces a file in one step, so that a crash leaves the old or the new one.
pub fn write_atomic(path: &Path, data: &[u8]) -> Result<(), String> {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let tmp = path.with_file_name(format!(".tmp-{}-{}", std::process::id(), name));
    let _ = fs::remove_file(&tmp);
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options
        .open(&tmp)
        .and_then(|mut f| f.write_all(data))
        .and_then(|_| fs::rename(&tmp, path))
        .map_err(|e| {
            let _ = fs::remove_file(&tmp);
            format!("{}: {}", path.display(), e)
        })
}

/// Waits until everything written to the vault's file system is on the disk.
fn sync_disk(root: &Path) -> Result<(), String> {
    let dir = File::open(root).map_err(|e| e.to_string())?;
    #[cfg(target_os = "linux")]
    {
        use std::os::fd::AsRawFd;
        if unsafe { libc::syncfs(dir.as_raw_fd()) } < 0 {
            return Err(std::io::Error::last_os_error().to_string());
        }
        Ok(())
    }
    #[cfg(not(target_os = "linux"))]
    dir.sync_all().map_err(|e| e.to_string())
}

/// Chunk ids become file names.
fn check_id(id: &str) -> Result<(), String> {
    if id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit()) {
        Ok(())
    } else {
        Err("Invalid chunk id in the vault's metadata".into())
    }
}

/// Keeps other processes from changing the vault. Released when dropped.
pub fn lock(vault: &AmanahVault) -> Result<File, String> {
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(vault.root.join("vault.lock"))
        .map_err(|e| format!("Read vault meta: {}", e))?;
    let end = Instant::now() + LOCK_WAIT;
    while file.try_lock().is_err() {
        if Instant::now() > end {
            return Err("The vault is in use. Is it mounted?".into());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Ok(file)
}

/// Overwrites and deletes the chunks that neither the vault, nor a snapshot,
/// nor `pinned` uses. Deletes nothing if that cannot be told for certain.
///
/// Overwriting does not reach old copies on SSDs and on copy-on-write file
/// systems. There, the encryption is what protects deleted data.
pub fn shred(
    vault: &AmanahVault,
    meta: &VaultMeta,
    ids: impl IntoIterator<Item = String>,
    pinned: &HashSet<String>,
) -> Result<usize, String> {
    let mut live = pinned.clone();
    let mut keep = |m: &VaultMeta| live.extend(m.all_chunks().map(|c| c.id.clone()));
    keep(meta);
    for s in fs::read_dir(vault.snapshots_dir())
        .map_err(|e| e.to_string())?
        .flatten()
    {
        if s.path().extension().is_none_or(|e| e != "json") {
            continue;
        }
        let problem = |e: String| format!("Snapshot {}: {}", s.path().display(), e);
        let raw = fs::read(s.path()).map_err(|e| problem(e.to_string()))?;
        keep(&serde_json::from_slice(&raw).map_err(|e| problem(e.to_string()))?);
    }
    let mut shredded = 0;
    for id in ids.into_iter().collect::<HashSet<_>>() {
        if live.contains(&id) || check_id(&id).is_err() {
            continue;
        }
        let path = vault.chunk_path(&id);
        let Ok(info) = fs::metadata(&path) else {
            continue;
        };
        OpenOptions::new()
            .write(true)
            .open(&path)
            .and_then(|mut f| {
                f.write_all(&vec![0u8; info.len() as usize])?;
                f.sync_all()
            })
            .and_then(|_| fs::remove_file(&path))
            .map_err(|e| format!("{}: {}", path.display(), e))?;
        shredded += 1;
    }
    Ok(shredded)
}

pub struct Store {
    pub vault: AmanahVault,
    pub meta: VaultMeta,
    base_key: [u8; 32],
    /// Chunks that lost a user and may have to be shredded.
    garbage: Vec<String>,
    _lock: File,
}

impl Store {
    pub fn open(root: &Path, passphrase: &str) -> Result<Self, String> {
        let vault = AmanahVault::new(root);
        // Before the lock, which would create a file in a wrong directory.
        vault.load_meta()?;
        let lock = lock(&vault)?;
        let meta = vault.load_meta()?;
        let base_key = vault.unlock_key(&meta, passphrase)?;
        Ok(Self {
            vault,
            meta,
            base_key,
            garbage: Vec::new(),
            _lock: lock,
        })
    }

    fn key(&self, cipher: &str) -> Result<[u8; 32], String> {
        AmanahVault::effective_key(&self.meta, &self.base_key, cipher)
    }

    /// Encrypts up to `CHUNK_SIZE` bytes. Equal content is stored once.
    pub fn put_piece(&self, cipher: &str, piece: &[u8]) -> Result<ChunkRef, String> {
        let key = self.key(cipher)?;
        let mut mac = <HmacSha256 as Mac>::new_from_slice(&key).expect("HMAC key");
        mac.update(cipher.as_bytes());
        mac.update(b":");
        mac.update(piece);
        let id = hex_encode(&mac.finalize().into_bytes())[..32].to_string();
        let path = self.vault.chunk_path(&id);
        if let Ok(blob) = fs::read(&path) {
            // A damaged copy must not be relied on. It is written again below.
            if decrypt_chunk(cipher, &key, &blob).is_ok_and(|p| p == piece) {
                return Ok(ChunkRef {
                    id,
                    cipher_sha256: sha256_hex(&blob),
                });
            }
        }
        let blob = encrypt_chunk(cipher, &key, piece)?;
        write_atomic(&path, &blob)?;
        Ok(ChunkRef {
            id,
            cipher_sha256: sha256_hex(&blob),
        })
    }

    pub fn get_piece(&self, cipher: &str, chunk: &ChunkRef) -> Result<Vec<u8>, String> {
        check_id(&chunk.id)?;
        let blob = fs::read(self.vault.chunk_path(&chunk.id))
            .map_err(|e| format!("Missing chunk {}: {}", chunk.id, e))?;
        if !constant_time_eq(&sha256_hex(&blob), &chunk.cipher_sha256) {
            return Err(format!("Integrity mismatch on chunk {}", chunk.id));
        }
        decrypt_chunk(cipher, &self.key(cipher)?, &blob)
    }

    pub fn read_all(
        &self,
        cipher: &str,
        chunks: &[ChunkRef],
        compressed: bool,
        size: usize,
    ) -> Result<Vec<u8>, String> {
        let mut raw = Vec::new();
        for c in chunks {
            raw.extend_from_slice(&self.get_piece(cipher, c)?);
        }
        if !compressed {
            return Ok(raw);
        }
        let mut plain = Vec::new();
        // One byte more than expected shows that the size is wrong.
        GzDecoder::new(raw.as_slice())
            .take(size as u64 + 1)
            .read_to_end(&mut plain)
            .map_err(|e| e.to_string())?;
        if plain.len() != size {
            return Err("The unpacked size does not match".into());
        }
        Ok(plain)
    }

    pub fn put_all(&self, cipher: &str, payload: &[u8]) -> Result<Vec<ChunkRef>, String> {
        if payload.is_empty() {
            return Ok(vec![self.put_piece(cipher, &[])?]);
        }
        payload
            .chunks(CHUNK_SIZE)
            .map(|p| self.put_piece(cipher, p))
            .collect()
    }

    pub fn discard<'a>(&mut self, chunks: impl IntoIterator<Item = &'a ChunkRef>) {
        self.garbage
            .extend(chunks.into_iter().map(|c| c.id.clone()));
    }

    /// Stores new content for a file. With `keep_old`, what it replaces
    /// becomes the newest version.
    pub fn replace(&mut self, name: &str, mut entry: VaultEntry, keep_old: bool) {
        entry.versions.clear();
        if let Some(mut old) = self.meta.files.remove(name) {
            entry.versions = std::mem::take(&mut old.versions);
            let changed = old.chunks != entry.chunks || old.original_size != entry.original_size;
            if changed && keep_old && old.original_size > 0 {
                entry.versions.push(FileVersion {
                    number: entry.versions.last().map_or(0, |v| v.number) + 1,
                    modified_unix: old.modified_unix,
                    original_size: old.original_size,
                    cipher: old.cipher,
                    chunks: old.chunks,
                    compressed: old.compressed,
                });
            } else if changed {
                self.discard(&old.chunks);
            }
        }
        let keep = self.meta.keep_versions.unwrap_or(DEFAULT_KEEP_VERSIONS);
        let excess = entry.versions.len().saturating_sub(keep);
        for v in entry.versions.drain(..excess) {
            self.discard(&v.chunks);
        }
        self.meta.files.insert(name.to_string(), entry);
    }

    /// Takes a file out of the vault, with its history.
    pub fn remove(&mut self, name: &str) -> Result<VaultEntry, String> {
        let entry = self
            .meta
            .files
            .remove(name)
            .ok_or_else(|| format!("Entry '{}' not found", name))?;
        self.discard(entry.all_chunks());
        Ok(entry)
    }

    pub fn restore_version(&mut self, name: &str, number: u64) -> Result<(), String> {
        let entry = self.meta.entry(name)?;
        let v = entry.version(number)?.clone();
        let restored = VaultEntry {
            original_size: v.original_size,
            cipher: v.cipher,
            chunks: v.chunks,
            compressed: v.compressed,
            modified_unix: now_unix(),
            versions: Vec::new(),
            ..entry.clone()
        };
        self.replace(name, restored, true);
        Ok(())
    }

    /// Writes the metadata. With `sync`, returns when it is safe on the disk.
    pub fn save(&mut self, sync: bool) -> Result<(), String> {
        self.meta.merkle_root = self.meta.compute_merkle_root();
        if sync {
            // The chunks first, so that the metadata never names missing ones.
            sync_disk(&self.vault.root)?;
        }
        self.vault.save_meta(&self.meta)?;
        if sync {
            sync_disk(&self.vault.root)?;
        }
        Ok(())
    }

    pub fn garbage_count(&self) -> usize {
        self.garbage.len()
    }

    /// Saves, then shreds what is no longer used. The order matters: after a
    /// crash, the metadata on the disk must not name shredded chunks.
    pub fn save_and_shred(&mut self, pinned: &HashSet<String>) -> Result<usize, String> {
        self.save(true)?;
        let ids = std::mem::take(&mut self.garbage);
        shred(&self.vault, &self.meta, ids, pinned)
    }

    /// Shreds every chunk that nothing uses, for example after a crash or a
    /// rollback.
    pub fn collect_garbage(&mut self) -> Result<usize, String> {
        for e in fs::read_dir(self.vault.chunks_dir())
            .map_err(|e| e.to_string())?
            .flatten()
        {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with(".tmp-") {
                fs::remove_file(e.path()).map_err(|e| e.to_string())?;
            } else if let Some(id) = name.strip_suffix(".chk") {
                self.garbage.push(id.to_string());
            }
        }
        self.save_and_shred(&HashSet::new())
    }
}
