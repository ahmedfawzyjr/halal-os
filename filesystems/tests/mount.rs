//! Uses a vault through a real FUSE mount and ordinary programs.
#![cfg(target_os = "linux")]

use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::os::unix::fs::{FileExt, MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

const BIN: &str = env!("CARGO_BIN_EXE_halalfs");
const PASS: &str = "a good passphrase";
const CHUNK: usize = 64 * 1024;

struct Vault {
    dir: PathBuf,
    daemon: Option<Child>,
}

fn text(o: &Output) -> String {
    let all = [&o.stdout[..], &o.stderr[..]].concat();
    String::from_utf8_lossy(&all).trim().to_string()
}

impl Vault {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("halalfs-{}-{}", name, std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("mnt")).unwrap();
        fs::write(dir.join("pass"), PASS).unwrap();
        let v = Self { dir, daemon: None };
        v.ok(&["--init"], &[]);
        v
    }

    fn cmd(&self, before: &[&str], after: &[&str]) -> Output {
        Command::new(BIN)
            .args(before)
            .arg(self.dir.join("vault"))
            .args(after)
            .arg("--passphrase-file")
            .arg(self.dir.join("pass"))
            .output()
            .unwrap()
    }

    fn ok(&self, before: &[&str], after: &[&str]) -> String {
        let o = self.cmd(before, after);
        assert!(o.status.success(), "{:?}: {}", before, text(&o));
        text(&o)
    }

    /// False, with the reason printed, if this system cannot mount FUSE.
    fn mount(&mut self, test: &str) -> bool {
        let out = File::create(self.dir.join("log")).unwrap();
        let mut child = Command::new(BIN)
            .arg("mount")
            .arg(self.dir.join("vault"))
            .arg(self.dir.join("mnt"))
            .arg("--passphrase-file")
            .arg(self.dir.join("pass"))
            .stdout(out.try_clone().unwrap())
            .stderr(Stdio::from(out))
            .spawn()
            .unwrap();
        let end = Instant::now() + Duration::from_secs(20);
        loop {
            let log = fs::read_to_string(self.dir.join("log")).unwrap();
            if log.contains("Mounted") {
                self.daemon = Some(child);
                return true;
            }
            if child.try_wait().unwrap().is_some() {
                assert!(log.contains("Cannot mount"), "{}", log);
                eprintln!("SKIPPED {}: {}", test, log.trim());
                return false;
            }
            assert!(Instant::now() < end, "mounting takes too long: {}", log);
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn unmount(&mut self) {
        if let Some(mut child) = self.daemon.take() {
            let o = Command::new(BIN)
                .arg("unmount")
                .arg(self.dir.join("mnt"))
                .output()
                .unwrap();
            assert!(o.status.success(), "{}", text(&o));
            assert!(child.wait().unwrap().success());
        }
    }

    fn path(&self, p: &str) -> PathBuf {
        self.dir.join("mnt").join(p)
    }

    fn chunks(&self) -> Vec<PathBuf> {
        fs::read_dir(self.dir.join("vault/chunks"))
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect()
    }
}

impl Drop for Vault {
    fn drop(&mut self) {
        if let Some(mut child) = self.daemon.take() {
            // SIGTERM unmounts.
            let _ = Command::new("kill").arg(child.id().to_string()).status();
            let _ = child.wait();
        }
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn random(n: usize) -> Vec<u8> {
    let mut v = vec![0; n];
    File::open("/dev/urandom")
        .unwrap()
        .read_exact(&mut v)
        .unwrap();
    v
}

fn contains(dir: &Path, needle: &[u8]) -> bool {
    fs::read_dir(dir).unwrap().flatten().any(|e| {
        if e.path().is_dir() {
            return contains(&e.path(), needle);
        }
        let data = fs::read(e.path()).unwrap();
        data.windows(needle.len()).any(|w| w == needle)
    })
}

#[test]
fn files_written_through_the_mount_are_encrypted_and_persist() {
    let mut v = Vault::new("persist");
    fs::write(v.dir.join("in.txt"), "from the command line").unwrap();
    let input = v.dir.join("in.txt");
    let input = input.to_str().unwrap();
    v.ok(&["--encrypt"], &["letters/old.txt", input]);
    v.ok(&["--encrypt"], &["packed.txt", input, "--compress"]);
    if !v.mount("files_written_through_the_mount_are_encrypted_and_persist") {
        return;
    }
    let read = |p: &str| fs::read_to_string(v.path(p)).unwrap();
    assert_eq!(read("letters/old.txt"), "from the command line");
    assert_eq!(read("packed.txt"), "from the command line");

    let big = random(CHUNK * 5 + 1234);
    fs::create_dir(v.path("photos")).unwrap();
    fs::write(v.path("photos/big.bin"), &big).unwrap();
    fs::write(v.path("secret.txt"), "my secret diary").unwrap();
    fs::set_permissions(v.path("secret.txt"), fs::Permissions::from_mode(0o640)).unwrap();
    assert!(fs::read(v.path("photos/big.bin")).unwrap() == big);
    assert!(!contains(&v.dir.join("vault"), b"my secret diary"));
    // No second program may change the vault meanwhile.
    let o = v.cmd(&["--encrypt"], &["x", input]);
    assert!(!o.status.success() && text(&o).contains("in use"));

    v.unmount();
    assert!(!v.path("secret.txt").exists());
    v.ok(&["--verify"], &[]);
    let out = v.dir.join("out");
    v.ok(&["--decrypt"], &["secret.txt", out.to_str().unwrap()]);
    assert_eq!(fs::read_to_string(&out).unwrap(), "my secret diary");

    assert!(v.mount("second mount"));
    assert!(fs::read(v.path("photos/big.bin")).unwrap() == big);
    let m = fs::metadata(v.path("secret.txt")).unwrap();
    assert_eq!((m.mode() & 0o777, m.len()), (0o640, 15));
    let used = fs::read_dir(v.path("")).unwrap().count();
    assert_eq!(used, 4);
}

#[test]
fn a_wrong_passphrase_mounts_nothing() {
    let v = Vault::new("wrong");
    fs::write(v.dir.join("pass"), "another passphrase").unwrap();
    let mnt = v.dir.join("mnt");
    let o = v.cmd(&["mount"], &[mnt.to_str().unwrap()]);
    assert!(!o.status.success() && text(&o).contains("Invalid passphrase"));
}

#[test]
fn folders_and_names_behave_like_on_any_disk() {
    let mut v = Vault::new("names");
    if !v.mount("folders_and_names_behave_like_on_any_disk") {
        return;
    }
    let sh = |script: &str| {
        let o = Command::new("bash")
            .args([
                "-c",
                &format!("set -e; cd '{}'; {}", v.path("").display(), script),
            ])
            .output()
            .unwrap();
        assert!(o.status.success(), "{}: {}", script, text(&o));
        text(&o)
    };
    sh("mkdir -p a/b/c; echo 1 > a/b/c/one; echo 2 > a/two; echo ملف > 'a/اسم عربي'");
    assert_eq!(sh("cat 'a/اسم عربي'"), "ملف");
    sh("mv a/b moved; test ! -e a/b; test \"$(cat moved/c/one)\" = 1");
    sh("echo new > a/two; echo x > y; mv y a/two; test \"$(cat a/two)\" = x; test ! -e y");
    sh("! rmdir moved 2>/dev/null; rm moved/c/one; rmdir moved/c moved; test ! -e moved");
    sh("! mkdir a 2>/dev/null; ! mv a a/inside 2>/dev/null; ! ln -s a link 2>/dev/null");
    assert_eq!(sh("ls a | wc -l"), "2");
    // Many files, and deleting them while the folder is being read.
    sh("mkdir many; for i in $(seq 300); do echo $i > many/$i; done; test $(ls many | wc -l) = 300");
    sh("rm -r many; test ! -e many");
    sh("echo first > log; echo second >> log; test $(wc -l < log) = 2");
    assert!(sh("df . | tail -1").contains("halalfs"));

    // A deleted file stays usable for the program that has it open.
    let mut f = OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        .open(v.path("gone"))
        .unwrap();
    f.write_all(b"still here").unwrap();
    fs::remove_file(v.path("gone")).unwrap();
    f.write_all(b"!").unwrap();
    f.seek(SeekFrom::Start(0)).unwrap();
    let mut s = String::new();
    f.read_to_string(&mut s).unwrap();
    assert_eq!(s, "still here!");
}

/// Compares random changes with the same changes to an ordinary file.
#[test]
fn random_writes_match_an_ordinary_file() {
    let mut v = Vault::new("random");
    if !v.mount("random_writes_match_an_ordinary_file") {
        return;
    }
    let open = |p: PathBuf| {
        let mut o = OpenOptions::new();
        o.read(true).write(true).create(true).truncate(false);
        o.open(p).unwrap()
    };
    let (plain, vault) = (v.dir.join("plain"), v.path("file"));
    let seed = random(8 * 200);
    let mut numbers = seed
        .chunks(8)
        .map(|c| u64::from_le_bytes(c.try_into().unwrap()));
    for _round in 0..8 {
        let (a, b) = (open(plain.clone()), open(vault.clone()));
        for _ in 0..6 {
            let n = numbers.next().unwrap();
            let offset = (n >> 8) % (CHUNK as u64 * 6);
            let len = (n >> 40) as usize % (CHUNK * 2);
            if n % 5 == 0 {
                a.set_len(offset).unwrap();
                b.set_len(offset).unwrap();
            } else {
                let data = random(len);
                a.write_all_at(&data, offset).unwrap();
                b.write_all_at(&data, offset).unwrap();
            }
        }
        drop((a, b));
        assert!(fs::read(&plain).unwrap() == fs::read(&vault).unwrap());
    }
    let expected = fs::read(&plain).unwrap();
    v.unmount();
    assert!(v.mount("again"));
    assert!(fs::read(v.path("file")).unwrap() == expected);
}

#[test]
fn a_small_change_to_a_big_file_stores_one_new_chunk() {
    let mut v = Vault::new("cow");
    if !v.mount("a_small_change_to_a_big_file_stores_one_new_chunk") {
        return;
    }
    let original = random(CHUNK * 20);
    fs::write(v.path("big"), &original).unwrap();
    assert_eq!(v.chunks().len(), 20);
    let f = OpenOptions::new().write(true).open(v.path("big")).unwrap();
    f.write_all_at(b"changed", CHUNK as u64 * 7 + 100).unwrap();
    drop(f);
    assert_eq!(v.chunks().len(), 21);
    v.unmount();
    let out = v.dir.join("out");
    v.ok(&["--export-version"], &["big", "1", out.to_str().unwrap()]);
    assert!(fs::read(&out).unwrap() == original);
}

#[test]
fn saved_files_keep_a_history_that_can_be_restored() {
    let mut v = Vault::new("history");
    if !v.mount("saved_files_keep_a_history_that_can_be_restored") {
        return;
    }
    fs::write(v.path("plan.txt"), "first plan").unwrap();
    fs::write(v.path("plan.txt"), "second plan").unwrap();
    // The way most editors save.
    fs::write(v.path(".plan.tmp"), "third plan").unwrap();
    fs::rename(v.path(".plan.tmp"), v.path("plan.txt")).unwrap();
    v.unmount();
    let versions = v.ok(&["--versions"], &["plan.txt"]);
    assert_eq!(versions.lines().count(), 3, "{}", versions);
    v.ok(&["--restore-version"], &["plan.txt", "1"]);
    let out = v.dir.join("out");
    let out = out.to_str().unwrap();
    v.ok(&["--decrypt"], &["plan.txt", out]);
    assert_eq!(fs::read_to_string(out).unwrap(), "first plan");
    // The restore itself can be undone.
    v.ok(&["--export-version"], &["plan.txt", "3", out]);
    assert_eq!(fs::read_to_string(out).unwrap(), "third plan");
    assert!(!v
        .cmd(&["--restore-version"], &["plan.txt", "9"])
        .status
        .success());

    // Only as many as wanted are kept, and the rest is shredded.
    v.ok(&["--keep-versions"], &["1"]);
    fs::write(v.dir.join("in"), "fourth plan").unwrap();
    let input = v.dir.join("in");
    v.ok(&["--encrypt"], &["plan.txt", input.to_str().unwrap()]);
    assert_eq!(v.ok(&["--versions"], &["plan.txt"]).lines().count(), 2);
    assert_eq!(v.chunks().len(), 2);
    v.ok(&["--verify"], &[]);
}

#[test]
fn deleted_data_is_shredded_but_snapshots_survive() {
    let mut v = Vault::new("shred");
    if !v.mount("deleted_data_is_shredded_but_snapshots_survive") {
        return;
    }
    fs::write(v.path("kept"), random(CHUNK)).unwrap();
    v.unmount();
    v.ok(&["--snapshot"], &["before"]);
    assert!(!v.cmd(&["--snapshot"], &["../../evil"]).status.success());
    assert!(v.mount("again"));
    fs::write(v.path("private"), random(CHUNK * 3)).unwrap();
    assert_eq!(v.chunks().len(), 4);
    fs::remove_file(v.path("private")).unwrap();
    fs::remove_file(v.path("kept")).unwrap();
    v.unmount();
    assert_eq!(v.chunks().len(), 1);
    v.ok(&["--rollback"], &["before"]);
    v.ok(&["--verify"], &[]);
}

#[test]
fn damaged_chunks_give_an_error_and_a_killed_mount_loses_nothing() {
    let mut v = Vault::new("damage");
    if !v.mount("damaged_chunks_give_an_error_and_a_killed_mount_loses_nothing") {
        return;
    }
    fs::write(v.path("safe"), "saved before the crash").unwrap();
    let mut child = v.daemon.take().unwrap();
    child.kill().unwrap();
    child.wait().unwrap();
    let o = Command::new(BIN)
        .arg("unmount")
        .arg(v.dir.join("mnt"))
        .output();
    assert!(o.unwrap().status.success());
    fs::write(
        v.dir.join("vault/chunks").join("0".repeat(32) + ".chk"),
        "left over",
    )
    .unwrap();
    assert!(v.mount("after the crash"));
    assert_eq!(
        fs::read_to_string(v.path("safe")).unwrap(),
        "saved before the crash"
    );
    assert_eq!(v.chunks().len(), 1);
    v.unmount();

    let chunk = v.chunks().remove(0);
    let mut data = fs::read(&chunk).unwrap();
    data[20] ^= 1;
    fs::write(&chunk, data).unwrap();
    assert!(v.mount("damaged"));
    assert!(fs::read(v.path("safe")).is_err());
}
