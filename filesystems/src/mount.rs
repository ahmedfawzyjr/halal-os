//! Shows an unlocked vault as a normal folder through FUSE.
//!
//! Files are kept encrypted in 64 KB chunks. Only chunks that a program
//! changes are decrypted, changed in memory and stored again under a new id.
//! Each time a file is opened, changed and closed, its former content becomes
//! a version that can be restored.

use crate::store::{now_unix, Store};
use crate::{auto_category_tag, ChunkRef, VaultEntry, CHUNK_SIZE};
use fuser::{
    BackgroundSession, Config, Errno, FileAttr, FileHandle, FileType, Filesystem, FopenFlags,
    Generation, INodeNo, LockOwner, Mode, MountOption, OpenFlags, Owner, RenameFlags, ReplyAttr,
    ReplyCreate, ReplyData, ReplyDirectory, ReplyEmpty, ReplyEntry, ReplyOpen, ReplyStatfs,
    ReplyWrite, Request, SecurityContext, Session, SetAttr, TimeOrNow, WriteFlags,
};
use std::collections::{HashMap, HashSet};
use std::ffi::{CString, OsStr};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::process::Command;
use std::sync::Mutex;
use std::time::{Duration, Instant, UNIX_EPOCH};

const TTL: Duration = Duration::from_secs(1);
const ROOT: u64 = 1;
const CHUNK: u64 = CHUNK_SIZE as u64;
/// Changed chunks that one file may hold in memory (8 MB).
const MAX_DIRTY: usize = 128;
const MAX_FILE_SIZE: u64 = 64 << 30;
/// Unused chunks are shredded in groups, because each time means waiting for
/// the disk.
const SHRED_COUNT: usize = 256;
const SHRED_AFTER: Duration = Duration::from_secs(5);

type Res<T> = Result<T, Errno>;

/// The kernel only carries a number, so the reason goes to our error output.
fn io_error(e: String) -> Errno {
    eprintln!("[halalfs] {}", e);
    if e.contains("No space left") {
        Errno::ENOSPC
    } else {
        Errno::EIO
    }
}

enum Slot {
    Stored(ChunkRef),
    Changed(Vec<u8>),
    /// Zeros that were never written.
    Hole,
}

/// Content of an open file. All slots but the last hold `CHUNK_SIZE` bytes.
struct Content {
    cipher: String,
    size: u64,
    slots: Vec<Slot>,
    dirty: bool,
    /// The chunk that was read last, as programs read in small steps.
    cache: Option<(usize, Vec<u8>)>,
}

impl Content {
    fn load(store: &Store, e: &VaultEntry) -> Result<Self, String> {
        let slots = if e.compressed {
            // Its chunks are pieces of the compressed stream. The file is
            // stored without compression if it is changed.
            store
                .read_all(&e.cipher, &e.chunks, true, e.original_size)?
                .chunks(CHUNK_SIZE)
                .map(|c| Slot::Changed(c.to_vec()))
                .collect()
        } else if e.original_size == 0 {
            Vec::new()
        } else {
            e.chunks.iter().cloned().map(Slot::Stored).collect()
        };
        let size = e.original_size as u64;
        if slots.len() as u64 != size.div_ceil(CHUNK) {
            return Err("The file's size does not match its chunks".into());
        }
        Ok(Self {
            cipher: e.cipher.clone(),
            size,
            slots,
            dirty: false,
            cache: None,
        })
    }

    fn slot_len(&self, i: usize) -> usize {
        (self.size - i as u64 * CHUNK).min(CHUNK) as usize
    }

    fn piece(&self, store: &Store, i: usize) -> Result<Vec<u8>, String> {
        let data = match &self.slots[i] {
            Slot::Stored(c) => store.get_piece(&self.cipher, c)?,
            Slot::Changed(d) => d.clone(),
            Slot::Hole => vec![0; self.slot_len(i)],
        };
        if data.len() != self.slot_len(i) {
            return Err("A chunk has the wrong size".into());
        }
        Ok(data)
    }

    fn read(&mut self, store: &Store, offset: u64, len: u64) -> Result<Vec<u8>, String> {
        let end = offset.saturating_add(len).min(self.size);
        let mut out = Vec::new();
        let mut at = offset;
        while at < end {
            let i = (at / CHUNK) as usize;
            if self.cache.as_ref().is_none_or(|(c, _)| *c != i) {
                self.cache = Some((i, self.piece(store, i)?));
            }
            let data = &self.cache.as_ref().expect("just filled").1;
            let from = (at % CHUNK) as usize;
            let to = data.len().min(from + (end - at) as usize);
            out.extend_from_slice(&data[from..to]);
            at += (to - from) as u64;
        }
        Ok(out)
    }

    fn set_size(&mut self, store: &Store, size: u64) -> Result<(), String> {
        if size == self.size {
            return Ok(());
        }
        self.cache = None;
        let (old_count, count) = (self.slots.len(), size.div_ceil(CHUNK) as usize);
        // The last chunk that stays may change its length.
        let edge = old_count.min(count);
        if edge > 0 {
            let i = edge - 1;
            let new_len = (size - i as u64 * CHUNK).min(CHUNK) as usize;
            if new_len != self.slot_len(i) && !matches!(self.slots[i], Slot::Hole) {
                let mut data = self.piece(store, i)?;
                data.resize(new_len, 0);
                self.slots[i] = Slot::Changed(data);
            }
        }
        self.slots.resize_with(count, || Slot::Hole);
        self.size = size;
        self.dirty = true;
        Ok(())
    }

    fn write(&mut self, store: &Store, offset: u64, data: &[u8]) -> Result<(), String> {
        let end = offset + data.len() as u64;
        if end > self.size {
            self.set_size(store, end)?;
        }
        self.cache = None;
        self.dirty = true;
        let mut done = 0;
        while done < data.len() {
            let at = offset + done as u64;
            let (i, from) = ((at / CHUNK) as usize, (at % CHUNK) as usize);
            let n = (self.slot_len(i) - from).min(data.len() - done);
            let part = &data[done..done + n];
            if n == self.slot_len(i) {
                self.slots[i] = Slot::Changed(part.to_vec());
            } else {
                if !matches!(self.slots[i], Slot::Changed(_)) {
                    self.slots[i] = Slot::Changed(self.piece(store, i)?);
                }
                if let Slot::Changed(d) = &mut self.slots[i] {
                    d[from..from + n].copy_from_slice(part);
                }
            }
            done += n;
        }
        let changed = |s: &&Slot| matches!(s, Slot::Changed(_));
        if self.slots.iter().filter(changed).count() > MAX_DIRTY {
            self.store_changes(store)?;
        }
        Ok(())
    }

    /// Encrypts the changed chunks and returns the list of all chunks.
    fn store_changes(&mut self, store: &Store) -> Result<Vec<ChunkRef>, String> {
        let mut zeros: Option<ChunkRef> = None;
        for i in 0..self.slots.len() {
            let stored = match &self.slots[i] {
                Slot::Stored(_) => continue,
                Slot::Changed(d) => store.put_piece(&self.cipher, d)?,
                Slot::Hole => match &zeros {
                    Some(z) if self.slot_len(i) == CHUNK_SIZE => z.clone(),
                    _ => {
                        let len = self.slot_len(i);
                        let z = store.put_piece(&self.cipher, &vec![0; len])?;
                        if len == CHUNK_SIZE {
                            zeros = Some(z.clone());
                        }
                        z
                    }
                },
            };
            self.slots[i] = Slot::Stored(stored);
        }
        Ok(self.stored().cloned().collect())
    }

    fn stored(&self) -> impl Iterator<Item = &ChunkRef> {
        self.slots.iter().filter_map(|s| match s {
            Slot::Stored(c) => Some(c),
            _ => None,
        })
    }
}

struct Node {
    path: String,
    dir: bool,
    opens: u32,
    content: Option<Content>,
    /// The content from before this session of opening is already a version.
    versioned: bool,
    /// Deleted or replaced while open. Lives until it is closed.
    detached: Option<VaultEntry>,
}

struct State {
    store: Store,
    nodes: HashMap<u64, Node>,
    by_path: HashMap<String, u64>,
    next: u64,
    listings: HashMap<u64, Vec<(u64, FileType, String)>>,
    next_listing: u64,
    last_shred: Instant,
    uid: u32,
    gid: u32,
}

fn parent_of(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(p, _)| p)
}

fn name_of(path: &str) -> &str {
    path.rsplit_once('/').map_or(path, |(_, n)| n)
}

fn join(dir: &str, name: &str) -> String {
    if dir.is_empty() {
        name.to_string()
    } else {
        format!("{}/{}", dir, name)
    }
}

/// True if an entry's name works as a path below the mount point.
fn is_path(name: &str) -> bool {
    !name.contains('\0')
        && name
            .split('/')
            .all(|p| !p.is_empty() && p != "." && p != ".." && p.len() <= 255)
}

impl State {
    fn new(store: Store) -> Self {
        let mut s = Self {
            store,
            nodes: HashMap::new(),
            by_path: HashMap::new(),
            next: ROOT,
            listings: HashMap::new(),
            next_listing: 1,
            last_shred: Instant::now(),
            uid: unsafe { libc::geteuid() },
            gid: unsafe { libc::getegid() },
        };
        s.add_node("", true);
        let names: Vec<String> = s.store.meta.files.keys().cloned().collect();
        for name in names {
            let blocked = std::iter::successors(Some(parent_of(&name)), |p| {
                (!p.is_empty()).then(|| parent_of(p))
            })
            .any(|p| s.store.meta.files.contains_key(p));
            if !is_path(&name) || blocked {
                eprintln!("[halalfs] '{}' cannot be shown as a file", name);
                continue;
            }
            s.add_parents(&name);
            s.add_node(&name, false);
        }
        let dirs: Vec<String> = s.store.meta.directories.iter().cloned().collect();
        for d in dirs {
            if is_path(&d) && !s.by_path.contains_key(&d) {
                s.add_parents(&d);
                s.add_node(&d, true);
            }
        }
        s
    }

    /// Lists the folders above a path, so that they stay when they get empty.
    fn add_parents(&mut self, path: &str) {
        let mut p = parent_of(path).to_string();
        while !p.is_empty() {
            self.store.meta.directories.insert(p.clone());
            if !self.by_path.contains_key(&p) {
                self.add_node(&p, true);
            }
            p = parent_of(&p).to_string();
        }
    }

    fn add_node(&mut self, path: &str, dir: bool) -> u64 {
        let ino = self.next;
        self.next += 1;
        self.by_path.insert(path.to_string(), ino);
        self.nodes.insert(
            ino,
            Node {
                path: path.to_string(),
                dir,
                opens: 0,
                content: None,
                versioned: false,
                detached: None,
            },
        );
        ino
    }

    fn node(&self, ino: u64) -> Res<&Node> {
        self.nodes.get(&ino).ok_or(Errno::ENOENT)
    }

    fn node_mut(&mut self, ino: u64) -> Res<&mut Node> {
        self.nodes.get_mut(&ino).ok_or(Errno::ENOENT)
    }

    fn child_path(&self, parent: u64, name: &OsStr) -> Res<String> {
        let parent = self.node(parent)?;
        if !parent.dir {
            return Err(Errno::ENOTDIR);
        }
        // Names are stored as text.
        let name = name.to_str().ok_or(Errno::EILSEQ)?;
        if name.len() > 255 {
            return Err(Errno::ENAMETOOLONG);
        }
        Ok(join(&parent.path, name))
    }

    fn child(&self, parent: u64, name: &OsStr) -> Res<(u64, String)> {
        let path = self.child_path(parent, name)?;
        let ino = self.by_path.get(&path).ok_or(Errno::ENOENT)?;
        Ok((*ino, path))
    }

    fn entry(&self, ino: u64) -> Res<&VaultEntry> {
        let node = self.node(ino)?;
        match &node.detached {
            Some(e) => Ok(e),
            None => self.store.meta.files.get(&node.path).ok_or(Errno::EISDIR),
        }
    }

    fn entry_mut(&mut self, ino: u64) -> Res<&mut VaultEntry> {
        let node = self.nodes.get_mut(&ino).ok_or(Errno::ENOENT)?;
        match &mut node.detached {
            Some(e) => Ok(e),
            None => self
                .store
                .meta
                .files
                .get_mut(&node.path)
                .ok_or(Errno::EISDIR),
        }
    }

    fn attr(&self, ino: u64) -> Res<FileAttr> {
        let node = self.node(ino)?;
        let (kind, size, perm, seconds, nlink) = if node.dir {
            (FileType::Directory, 0, 0o700, 0, 2)
        } else {
            let e = self.entry(ino)?;
            let size = node
                .content
                .as_ref()
                .map_or(e.original_size as u64, |c| c.size);
            let links = u32::from(node.detached.is_none());
            let mode = e.mode.unwrap_or(0o600);
            (FileType::RegularFile, size, mode, e.modified_unix, links)
        };
        let time = UNIX_EPOCH + Duration::from_secs(seconds);
        Ok(FileAttr {
            ino: INodeNo(ino),
            size,
            blocks: size.div_ceil(512),
            atime: time,
            mtime: time,
            ctime: time,
            crtime: time,
            kind,
            perm,
            nlink,
            uid: self.uid,
            gid: self.gid,
            rdev: 0,
            blksize: CHUNK_SIZE as u32,
            flags: 0,
        })
    }

    /// Runs `f` on the file's content, which is loaded if it is not yet.
    fn with_content<T>(
        &mut self,
        ino: u64,
        f: impl FnOnce(&mut Content, &Store) -> Result<T, String>,
    ) -> Res<T> {
        if self.node(ino)?.content.is_none() {
            let content = Content::load(&self.store, self.entry(ino)?).map_err(io_error)?;
            self.node_mut(ino)?.content = Some(content);
        }
        let node = self.nodes.get_mut(&ino).ok_or(Errno::ENOENT)?;
        let content = node.content.as_mut().expect("loaded above");
        f(content, &self.store).map_err(io_error)
    }

    /// Makes changed content the file's content in the vault.
    fn commit(&mut self, ino: u64) -> Res<()> {
        let Some(node) = self.nodes.get_mut(&ino) else {
            return Ok(());
        };
        let Some(content) = node.content.as_mut().filter(|c| c.dirty) else {
            return Ok(());
        };
        if node.detached.is_some() {
            return Ok(());
        }
        let chunks = content.store_changes(&self.store).map_err(io_error)?;
        let (path, size) = (node.path.clone(), content.size as usize);
        let keep_old = !node.versioned;
        let old = self.store.meta.files.get(&path).ok_or(Errno::EIO)?;
        let entry = VaultEntry {
            original_size: size,
            chunks,
            compressed: false,
            versions: Vec::new(),
            ..old.clone()
        };
        let had_content = old.original_size > 0;
        self.store.replace(&path, entry, keep_old);
        self.store.save(false).map_err(io_error)?;
        let node = self.node_mut(ino)?;
        node.versioned |= had_content || size > 0;
        if let Some(c) = node.content.as_mut() {
            c.dirty = false;
        }
        self.tidy(false)
    }

    /// Shreds unused chunks if there are many or if it has been a while.
    fn tidy(&mut self, now: bool) -> Res<()> {
        let count = self.store.garbage_count();
        let due = count >= SHRED_COUNT || self.last_shred.elapsed() > SHRED_AFTER;
        if count == 0 || !(now || due) {
            return Ok(());
        }
        self.last_shred = Instant::now();
        let mut pinned = HashSet::new();
        for n in self.nodes.values() {
            let open = n.content.iter().flat_map(|c| c.stored());
            let gone = n.detached.iter().flat_map(|e| &e.chunks);
            pinned.extend(open.chain(gone).map(|c| c.id.clone()));
        }
        self.store.save_and_shred(&pinned).map_err(io_error)?;
        Ok(())
    }

    /// Ends a name. If the file is open, it stays usable until it is closed.
    fn detach(&mut self, ino: u64, entry: VaultEntry) {
        if let Some(path) = self.nodes.get(&ino).map(|n| n.path.clone()) {
            self.by_path.remove(&path);
        }
        match self.nodes.get_mut(&ino) {
            Some(n) if n.opens > 0 => n.detached = Some(entry),
            _ => {
                self.nodes.remove(&ino);
            }
        }
    }

    fn create(&mut self, parent: u64, name: &OsStr, mode: u16) -> Res<u64> {
        let path = self.child_path(parent, name)?;
        if self.by_path.contains_key(&path) {
            return Err(Errno::EEXIST);
        }
        let entry = VaultEntry {
            original_size: 0,
            cipher: self.store.meta.default_cipher.clone(),
            chunks: Vec::new(),
            tags: vec![auto_category_tag(&path).to_string()],
            compressed: false,
            modified_unix: now_unix(),
            mode: Some(mode & 0o777),
            versions: Vec::new(),
        };
        self.store.meta.files.insert(path.clone(), entry);
        self.store.save(false).map_err(io_error)?;
        Ok(self.add_node(&path, false))
    }

    fn open(&mut self, ino: u64) -> Res<()> {
        let node = self.node_mut(ino)?;
        if node.dir {
            return Err(Errno::EISDIR);
        }
        node.opens += 1;
        Ok(())
    }

    fn release(&mut self, ino: u64) -> Res<()> {
        let result = self.commit(ino);
        let node = self.node_mut(ino)?;
        node.opens = node.opens.saturating_sub(1);
        if node.opens > 0 {
            return result;
        }
        let content = node.content.take();
        node.versioned = false;
        if let Some(entry) = node.detached.take() {
            self.nodes.remove(&ino);
            self.store.discard(&entry.chunks);
            self.store.discard(content.iter().flat_map(|c| c.stored()));
            self.tidy(false)?;
        }
        result
    }

    fn setattr(&mut self, ino: u64, changes: &SetAttr) -> Res<()> {
        let other = |want: Option<u32>, have: u32| want.is_some_and(|w| w != have);
        if other(changes.uid, self.uid) || other(changes.gid, self.gid) {
            return Err(Errno::EPERM);
        }
        if self.node(ino)?.dir {
            return Ok(());
        }
        if let Some(size) = changes.size {
            if size > MAX_FILE_SIZE {
                return Err(Errno::EFBIG);
            }
            self.with_content(ino, |c, s| c.set_size(s, size))?;
            self.entry_mut(ino)?.modified_unix = now_unix();
            // For an open file, this is part of changes that end with a close.
            if self.node(ino)?.opens == 0 {
                self.commit(ino)?;
                let node = self.node_mut(ino)?;
                node.content = None;
                node.versioned = false;
            }
        }
        let mode = changes.mode.map(|m| m.bits() & 0o777);
        let time = changes.mtime.map(|t| match t {
            TimeOrNow::Now => now_unix(),
            TimeOrNow::SpecificTime(t) => t.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()),
        });
        if mode.is_some() || time.is_some() {
            let e = self.entry_mut(ino)?;
            e.mode = mode.or(e.mode);
            e.modified_unix = time.unwrap_or(e.modified_unix);
            self.store.save(false).map_err(io_error)?;
        }
        Ok(())
    }

    fn mkdir(&mut self, parent: u64, name: &OsStr) -> Res<u64> {
        let path = self.child_path(parent, name)?;
        if self.by_path.contains_key(&path) {
            return Err(Errno::EEXIST);
        }
        self.store.meta.directories.insert(path.clone());
        self.store.save(false).map_err(io_error)?;
        Ok(self.add_node(&path, true))
    }

    fn is_empty(&self, dir: &str) -> bool {
        !self
            .by_path
            .keys()
            .any(|p| !p.is_empty() && parent_of(p) == dir)
    }

    fn rmdir(&mut self, parent: u64, name: &OsStr) -> Res<()> {
        let (ino, path) = self.child(parent, name)?;
        if !self.node(ino)?.dir {
            return Err(Errno::ENOTDIR);
        }
        if !self.is_empty(&path) {
            return Err(Errno::ENOTEMPTY);
        }
        self.store.meta.directories.remove(&path);
        self.store.save(false).map_err(io_error)?;
        self.by_path.remove(&path);
        self.nodes.remove(&ino);
        Ok(())
    }

    fn unlink(&mut self, parent: u64, name: &OsStr) -> Res<()> {
        let (ino, path) = self.child(parent, name)?;
        if self.node(ino)?.dir {
            return Err(Errno::EISDIR);
        }
        let entry = self.store.remove(&path).map_err(io_error)?;
        self.store.save(false).map_err(io_error)?;
        self.detach(ino, entry);
        self.tidy(false)
    }

    fn rename(&mut self, from: (u64, &OsStr), to: (u64, &OsStr), no_replace: bool) -> Res<()> {
        let (ino, old) = self.child(from.0, from.1)?;
        let new = self.child_path(to.0, to.1)?;
        if old == new {
            return Ok(());
        }
        let target = self.by_path.get(&new).copied();
        if target.is_some() && no_replace {
            return Err(Errno::EEXIST);
        }
        if self.node(ino)?.dir {
            if new.starts_with(&format!("{}/", old)) {
                return Err(Errno::EINVAL);
            }
            if let Some(t) = target {
                if !self.node(t)?.dir {
                    return Err(Errno::ENOTDIR);
                }
                if !self.is_empty(&new) {
                    return Err(Errno::ENOTEMPTY);
                }
                self.nodes.remove(&t);
            }
            self.move_dir(&old, &new);
        } else {
            if let Some(t) = target {
                if self.node(t)?.dir {
                    return Err(Errno::EISDIR);
                }
            }
            self.commit(ino)?;
            self.move_file(ino, &old, &new, target);
        }
        self.store.save(false).map_err(io_error)?;
        self.tidy(false)
    }

    fn move_file(&mut self, ino: u64, old: &str, new: &str, target: Option<u64>) {
        let Some(mut entry) = self.store.meta.files.remove(old) else {
            return;
        };
        if let Some(t) = target {
            // Editors save by writing a new file and renaming it over the old
            // one. The history belongs to the name that the user knows.
            for v in std::mem::take(&mut entry.versions) {
                self.store.discard(&v.chunks);
            }
            if let Some(replaced) = self.store.meta.files.get(new).cloned() {
                for tag in &replaced.tags {
                    if !entry.tags.contains(tag) {
                        entry.tags.push(tag.clone());
                    }
                }
                self.detach(t, replaced);
            }
            self.store.replace(new, entry, true);
        } else {
            self.store.meta.files.insert(new.to_string(), entry);
        }
        self.by_path.remove(old);
        self.by_path.insert(new.to_string(), ino);
        if let Some(n) = self.nodes.get_mut(&ino) {
            n.path = new.to_string();
        }
    }

    fn move_dir(&mut self, old: &str, new: &str) {
        let inside = format!("{}/", old);
        let moved = |p: &str| -> Option<String> {
            (p == old || p.starts_with(&inside)).then(|| format!("{}{}", new, &p[old.len()..]))
        };
        let meta = &mut self.store.meta;
        meta.files = std::mem::take(&mut meta.files)
            .into_iter()
            .map(|(p, e)| (moved(&p).unwrap_or(p), e))
            .collect();
        meta.directories = std::mem::take(&mut meta.directories)
            .into_iter()
            .map(|p| moved(&p).unwrap_or(p))
            .collect();
        self.by_path = std::mem::take(&mut self.by_path)
            .into_iter()
            .filter(|(p, _)| p != new)
            .map(|(p, i)| (moved(&p).unwrap_or(p), i))
            .collect();
        for n in self.nodes.values_mut().filter(|n| n.detached.is_none()) {
            if let Some(p) = moved(&n.path) {
                n.path = p;
            }
        }
    }

    fn list(&self, ino: u64) -> Res<Vec<(u64, FileType, String)>> {
        let node = self.node(ino)?;
        if !node.dir {
            return Err(Errno::ENOTDIR);
        }
        let up = self.by_path.get(parent_of(&node.path)).copied();
        let mut out: Vec<_> = self
            .by_path
            .iter()
            .filter(|(p, _)| !p.is_empty() && parent_of(p) == node.path)
            .map(|(p, i)| {
                let dir = self.nodes.get(i).is_some_and(|n| n.dir);
                let kind = if dir {
                    FileType::Directory
                } else {
                    FileType::RegularFile
                };
                (*i, kind, name_of(p).to_string())
            })
            .collect();
        out.sort_by(|a, b| a.2.cmp(&b.2));
        out.insert(0, (up.unwrap_or(ROOT), FileType::Directory, "..".into()));
        out.insert(0, (ino, FileType::Directory, ".".into()));
        Ok(out)
    }
}

struct VaultFs {
    state: Mutex<State>,
}

impl VaultFs {
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        // After a panic the state could be half changed, so nothing may use it.
        self.state.lock().expect("an earlier request failed badly")
    }

    fn reply_entry(&self, ino: Res<u64>, state: &State, reply: ReplyEntry) {
        match ino.and_then(|i| state.attr(i)) {
            Ok(a) => reply.entry(&TTL, &a, Generation(0)),
            Err(e) => reply.error(e),
        }
    }
}

fn finish(result: Res<()>, reply: ReplyEmpty) {
    match result {
        Ok(()) => reply.ok(),
        Err(e) => reply.error(e),
    }
}

impl Filesystem for VaultFs {
    fn destroy(&self) {
        let mut s = self.state();
        let open: Vec<u64> = s.nodes.keys().copied().collect();
        for ino in open {
            if s.commit(ino).is_err() {
                eprintln!("[halalfs] a file could not be saved");
            }
        }
        // Nothing is open any more, so nothing has to be kept for it.
        for n in s.nodes.values_mut() {
            n.content = None;
            n.detached = None;
        }
        let saved = s.store.save(true).map_err(io_error);
        if saved.and_then(|_| s.tidy(true)).is_err() {
            eprintln!("[halalfs] the vault could not be saved");
        }
    }

    fn lookup(&self, _: &Request, parent: INodeNo, name: &OsStr, reply: ReplyEntry) {
        let s = self.state();
        self.reply_entry(s.child(parent.0, name).map(|(i, _)| i), &s, reply);
    }

    fn getattr(&self, _: &Request, ino: INodeNo, _: Option<FileHandle>, reply: ReplyAttr) {
        match self.state().attr(ino.0) {
            Ok(a) => reply.attr(&TTL, &a),
            Err(e) => reply.error(e),
        }
    }

    fn setattr(
        &self,
        _: &Request,
        ino: INodeNo,
        changes: SetAttr,
        _: Option<FileHandle>,
        _: bool,
        reply: ReplyAttr,
    ) {
        let mut s = self.state();
        match s.setattr(ino.0, &changes).and_then(|_| s.attr(ino.0)) {
            Ok(a) => reply.attr(&TTL, &a),
            Err(e) => reply.error(e),
        }
    }

    fn mkdir(
        &self,
        _: &Request,
        parent: INodeNo,
        name: &OsStr,
        _: Mode,
        _: Mode,
        _: Owner,
        _: &[SecurityContext<'_>],
        reply: ReplyEntry,
    ) {
        let mut s = self.state();
        let made = s.mkdir(parent.0, name);
        self.reply_entry(made, &s, reply);
    }

    fn unlink(&self, _: &Request, parent: INodeNo, name: &OsStr, reply: ReplyEmpty) {
        finish(self.state().unlink(parent.0, name), reply);
    }

    fn rmdir(&self, _: &Request, parent: INodeNo, name: &OsStr, reply: ReplyEmpty) {
        finish(self.state().rmdir(parent.0, name), reply);
    }

    fn rename(
        &self,
        _: &Request,
        parent: INodeNo,
        name: &OsStr,
        newparent: INodeNo,
        newname: &OsStr,
        flags: RenameFlags,
        _: Option<Owner>,
        reply: ReplyEmpty,
    ) {
        let no_replace = flags == RenameFlags::RENAME_NOREPLACE;
        if !flags.is_empty() && !no_replace {
            return reply.error(Errno::EINVAL);
        }
        let result = self
            .state()
            .rename((parent.0, name), (newparent.0, newname), no_replace);
        finish(result, reply);
    }

    fn open(&self, _: &Request, ino: INodeNo, _: OpenFlags, _: bool, reply: ReplyOpen) {
        match self.state().open(ino.0) {
            Ok(()) => reply.opened(FileHandle(0), FopenFlags::empty()),
            Err(e) => reply.error(e),
        }
    }

    fn create(
        &self,
        _: &Request,
        parent: INodeNo,
        name: &OsStr,
        mode: Mode,
        umask: Mode,
        _: OpenFlags,
        _: bool,
        _: Owner,
        _: &[SecurityContext<'_>],
        reply: ReplyCreate,
    ) {
        let mut s = self.state();
        let made = s
            .create(parent.0, name, mode.bits() & !umask.bits())
            .and_then(|ino| s.open(ino).and_then(|_| s.attr(ino)));
        match made {
            Ok(a) => reply.created(&TTL, &a, Generation(0), FileHandle(0), FopenFlags::empty()),
            Err(e) => reply.error(e),
        }
    }

    fn read(
        &self,
        _: &Request,
        ino: INodeNo,
        _: FileHandle,
        offset: u64,
        size: u32,
        _: OpenFlags,
        _: Option<LockOwner>,
        reply: ReplyData,
    ) {
        match self
            .state()
            .with_content(ino.0, |c, s| c.read(s, offset, size.into()))
        {
            Ok(d) => reply.data(&d),
            Err(e) => reply.error(e),
        }
    }

    fn write(
        &self,
        _: &Request,
        ino: INodeNo,
        _: FileHandle,
        offset: u64,
        data: &[u8],
        _: WriteFlags,
        _: OpenFlags,
        _: Option<LockOwner>,
        reply: ReplyWrite,
    ) {
        let end = offset.checked_add(data.len() as u64);
        if end.is_none_or(|e| e > MAX_FILE_SIZE) {
            return reply.error(Errno::EFBIG);
        }
        let mut s = self.state();
        let result = s
            .with_content(ino.0, |c, store| c.write(store, offset, data))
            .and_then(|_| s.entry_mut(ino.0).map(|e| e.modified_unix = now_unix()));
        match result {
            Ok(()) => reply.written(data.len() as u32),
            Err(e) => reply.error(e),
        }
    }

    fn flush(&self, _: &Request, ino: INodeNo, _: FileHandle, _: LockOwner, reply: ReplyEmpty) {
        finish(self.state().commit(ino.0), reply);
    }

    fn fsync(&self, _: &Request, ino: INodeNo, _: FileHandle, _: bool, reply: ReplyEmpty) {
        let mut s = self.state();
        let result = s
            .commit(ino.0)
            .and_then(|_| s.store.save(true).map_err(io_error));
        finish(result, reply);
    }

    fn fsyncdir(&self, _: &Request, _: INodeNo, _: FileHandle, _: bool, reply: ReplyEmpty) {
        finish(self.state().store.save(true).map_err(io_error), reply);
    }

    fn release(
        &self,
        _: &Request,
        ino: INodeNo,
        _: FileHandle,
        _: OpenFlags,
        _: Option<LockOwner>,
        _: bool,
        reply: ReplyEmpty,
    ) {
        finish(self.state().release(ino.0), reply);
    }

    /// Lists the folder once, so that it can be emptied while it is read.
    fn opendir(&self, _: &Request, ino: INodeNo, _: OpenFlags, reply: ReplyOpen) {
        let mut s = self.state();
        match s.list(ino.0) {
            Ok(l) => {
                let id = s.next_listing;
                s.next_listing += 1;
                s.listings.insert(id, l);
                reply.opened(FileHandle(id), FopenFlags::empty());
            }
            Err(e) => reply.error(e),
        }
    }

    fn readdir(
        &self,
        _: &Request,
        _: INodeNo,
        fh: FileHandle,
        offset: u64,
        mut reply: ReplyDirectory,
    ) {
        let s = self.state();
        let Some(list) = s.listings.get(&fh.0) else {
            return reply.error(Errno::EBADF);
        };
        for (i, (ino, kind, name)) in list.iter().enumerate().skip(offset as usize) {
            if reply.add(INodeNo(*ino), i as u64 + 1, *kind, name) {
                break;
            }
        }
        reply.ok();
    }

    fn releasedir(&self, _: &Request, _: INodeNo, fh: FileHandle, _: OpenFlags, reply: ReplyEmpty) {
        self.state().listings.remove(&fh.0);
        reply.ok();
    }

    /// Free space of the disk that holds the vault.
    fn statfs(&self, _: &Request, _: INodeNo, reply: ReplyStatfs) {
        let s = self.state();
        let mut v: libc::statvfs = unsafe { std::mem::zeroed() };
        let path = CString::new(s.store.vault.root.as_os_str().as_bytes());
        if !path.is_ok_and(|p| unsafe { libc::statvfs(p.as_ptr(), &mut v) } == 0) {
            return reply.error(Errno::EIO);
        }
        reply.statfs(
            v.f_blocks,
            v.f_bfree,
            v.f_bavail,
            v.f_files,
            v.f_ffree,
            v.f_bsize as u32,
            255,
            v.f_frsize as u32,
        );
    }
}

fn session(store: Store, dir: &Path, read_only: bool) -> Result<Session<VaultFs>, String> {
    let mut config = Config::default();
    config.mount_options = vec![
        MountOption::FSName("halalfs".into()),
        MountOption::Subtype("halalfs".into()),
        MountOption::DefaultPermissions,
        MountOption::NoDev,
        MountOption::NoSuid,
        MountOption::NoAtime,
    ];
    if read_only {
        config.mount_options.push(MountOption::RO);
    }
    let fs = VaultFs {
        state: Mutex::new(State::new(store)),
    };
    Session::new(fs, dir, &config).map_err(|e| format!("Cannot mount on {}: {}", dir.display(), e))
}

/// Mounts the vault until it is unmounted, or until SIGINT or SIGTERM.
pub fn run(vault: &Path, dir: &Path, passphrase: &str, read_only: bool) -> Result<(), String> {
    let mut store = Store::open(vault, passphrase)?;
    let real = |p: &Path| {
        p.canonicalize()
            .map_err(|e| format!("{}: {}", p.display(), e))
    };
    let (vault_dir, mount_dir) = (real(vault)?, real(dir)?);
    if vault_dir.starts_with(&mount_dir) || mount_dir.starts_with(&vault_dir) {
        return Err("The vault and the mount point must not contain each other".into());
    }
    if !read_only {
        // Left behind if an earlier mount ended without unmounting.
        store.collect_garbage()?;
    }
    // Before any thread starts, so that all of them inherit it.
    let mut signals: libc::sigset_t = unsafe { std::mem::zeroed() };
    unsafe {
        libc::sigemptyset(&mut signals);
        libc::sigaddset(&mut signals, libc::SIGINT);
        libc::sigaddset(&mut signals, libc::SIGTERM);
        libc::pthread_sigmask(libc::SIG_BLOCK, &signals, std::ptr::null_mut());
    }
    let mut session = session(store, &mount_dir, read_only)?;
    let mut unmounter = session.unmount_callable();
    let busy = mount_dir.clone();
    std::thread::spawn(move || loop {
        let mut signal = 0;
        unsafe { libc::sigwait(&signals, &mut signal) };
        if let Err(e) = unmounter.unmount() {
            eprintln!("Error: {} is still in use: {}", busy.display(), e);
        }
    });
    println!("Mounted {} on {}", vault.display(), mount_dir.display());
    let background: BackgroundSession = session.spawn().map_err(|e| e.to_string())?;
    background.join().map_err(|e| e.to_string())
}

pub fn unmount(dir: &Path) -> Result<(), String> {
    if unsafe { libc::geteuid() } == 0 {
        let path = CString::new(dir.as_os_str().as_bytes()).map_err(|e| e.to_string())?;
        if unsafe { libc::umount2(path.as_ptr(), libc::UMOUNT_NOFOLLOW) } < 0 {
            let e = std::io::Error::last_os_error();
            return Err(format!("{}: {}", dir.display(), e));
        }
        return Ok(());
    }
    let status = Command::new("fusermount3")
        .arg("-u")
        .arg("--")
        .arg(dir)
        .status()
        .map_err(|e| format!("Cannot run fusermount3 (package fuse3): {}", e))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{} could not be unmounted", dir.display()))
    }
}
