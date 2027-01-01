//! Finds newly mounted removable media through `/proc/self/mountinfo`.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{Read, Seek};
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};
use std::time::Duration;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mount {
    pub id: u32,
    /// `major:minor` of the device.
    pub device: String,
    pub point: PathBuf,
    pub kind: String,
}

/// Mountinfo writes space, tab, newline and backslash as octal escapes.
fn unescape(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let code = s
            .get(i + 1..i + 4)
            .filter(|_| bytes[i] == b'\\')
            .and_then(|d| u8::from_str_radix(d, 8).ok());
        match code {
            Some(c) => {
                out.push(c);
                i += 4;
            }
            None => {
                out.push(bytes[i]);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub fn parse(text: &str) -> Vec<Mount> {
    text.lines()
        .filter_map(|line| {
            let (left, right) = line.split_once(" - ")?;
            let mut f = left.split(' ');
            let id = f.next()?.parse().ok()?;
            let device = f.nth(1)?.to_string();
            let point = PathBuf::from(unescape(f.nth(1)?));
            let kind = right.split(' ').next()?.to_string();
            Some(Mount {
                id,
                device,
                point,
                kind,
            })
        })
        .collect()
}

/// True if the device, or the disk it is a partition of, is removable or on
/// the USB bus. `sys` is `/sys` except in tests.
pub fn is_removable(sys: &Path, device: &str) -> bool {
    let Ok(real) = sys.join("dev/block").join(device).canonicalize() else {
        return false;
    };
    let usb = real
        .components()
        .any(|c| c.as_os_str().to_string_lossy().starts_with("usb"));
    let removable = [Some(real.as_path()), real.parent()]
        .into_iter()
        .flatten()
        .any(|d| fs::read_to_string(d.join("removable")).is_ok_and(|v| v.trim() == "1"));
    usb || removable
}

pub struct MountWatcher {
    file: File,
    known: BTreeMap<u32, Mount>,
}

impl MountWatcher {
    /// Starts with the current mounts as known. Use `current` for those.
    pub fn new() -> Result<Self, String> {
        let file = File::open("/proc/self/mountinfo").map_err(|e| e.to_string())?;
        let mut w = Self {
            file,
            known: BTreeMap::new(),
        };
        w.refresh()?;
        Ok(w)
    }

    pub fn current(&self) -> Vec<Mount> {
        self.known.values().cloned().collect()
    }

    fn refresh(&mut self) -> Result<Vec<Mount>, String> {
        let mut text = String::new();
        self.file
            .rewind()
            .and_then(|_| self.file.read_to_string(&mut text))
            .map_err(|e| e.to_string())?;
        let now: BTreeMap<u32, Mount> = parse(&text).into_iter().map(|m| (m.id, m)).collect();
        let fresh = now
            .values()
            .filter(|m| self.known.get(&m.id) != Some(m))
            .cloned()
            .collect();
        self.known = now;
        Ok(fresh)
    }

    /// Waits up to `timeout` for the kernel to report a change, then returns
    /// the mounts that are new.
    pub fn wait(&mut self, timeout: Duration) -> Result<Vec<Mount>, String> {
        let mut poll = libc::pollfd {
            fd: self.file.as_raw_fd(),
            events: libc::POLLPRI,
            revents: 0,
        };
        let ms = timeout.as_millis().min(i32::MAX as u128) as i32;
        if unsafe { libc::poll(&mut poll, 1, ms) } <= 0 {
            return Ok(Vec::new());
        }
        self.refresh()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    #[test]
    fn mountinfo_lines_are_parsed() {
        let text = "36 35 8:17 / /media/My\\040Disk rw,nosuid shared:1 - vfat /dev/sdb1 rw\n\
                    22 1 0:21 / /proc rw - proc proc rw\n";
        let m = parse(text);
        assert_eq!(m[0].point, Path::new("/media/My Disk"));
        assert_eq!((m[0].device.as_str(), m[0].kind.as_str()), ("8:17", "vfat"));
        assert_eq!(m.len(), 2);
    }

    #[test]
    fn removable_is_read_from_the_whole_disk() {
        let sys = std::env::temp_dir().join(format!("halal-sys-{}", std::process::id()));
        let _ = fs::remove_dir_all(&sys);
        let part = |disk: &str, flag: &str, dev: &str| {
            let d = sys.join(disk);
            fs::create_dir_all(d.join("part1")).unwrap();
            fs::create_dir_all(sys.join("dev/block")).unwrap();
            fs::write(d.join("removable"), flag).unwrap();
            symlink(d.join("part1"), sys.join("dev/block").join(dev)).unwrap();
        };
        part("devices/pci/ata1/sda", "0\n", "8:1");
        part("devices/pci/ata2/sdb", "1\n", "8:17");
        // USB hard disks say that they are not removable.
        part("devices/pci/usb1/1-1/sdc", "0\n", "8:33");
        assert!(!is_removable(&sys, "8:1"));
        assert!(is_removable(&sys, "8:17"));
        assert!(is_removable(&sys, "8:33"));
        assert!(!is_removable(&sys, "0:21"));
        let _ = fs::remove_dir_all(&sys);
    }
}
