//! Btrfs volumes on loop devices. Needs root and a kernel with Btrfs.
#![cfg(target_os = "linux")]

use std::fs::{self, OpenOptions};
use std::os::unix::fs::FileExt;
use std::path::PathBuf;
use std::process::{Command, Output};

const BIN: &str = env!("CARGO_BIN_EXE_halalfs");
const MB: u64 = 1024 * 1024;

fn text(o: &Output) -> String {
    let all = [&o.stdout[..], &o.stderr[..]].concat();
    String::from_utf8_lossy(&all).trim().to_string()
}

fn sh(program: &str, args: &[&str]) -> Result<String, String> {
    let o = Command::new(program)
        .args(args)
        .output()
        .map_err(|e| format!("{}: {}", program, e))?;
    if o.status.success() {
        Ok(text(&o))
    } else {
        Err(format!("{}: {}", program, text(&o)))
    }
}

fn btrfs(args: &[&str]) -> Output {
    Command::new(BIN).arg("btrfs").args(args).output().unwrap()
}

fn ok(args: &[&str]) -> String {
    let o = btrfs(args);
    assert!(o.status.success(), "{:?}: {}", args, text(&o));
    text(&o)
}

/// Disks made of files, and a mount point. Undone when dropped.
struct Disks {
    dir: PathBuf,
    loops: Vec<String>,
}

impl Disks {
    fn new(name: &str, count: usize) -> Option<Self> {
        let dir = std::env::temp_dir().join(format!("halalfs-{}-{}", name, std::process::id()));
        fs::create_dir_all(dir.join("mnt")).unwrap();
        let mut d = Self {
            dir,
            loops: Vec::new(),
        };
        let mut add = |i: usize| -> Result<(), String> {
            sh("mkfs.btrfs", &["--version"])?;
            let image = d.image(i);
            fs::File::create(&image)
                .and_then(|f| f.set_len(256 * MB))
                .map_err(|e| e.to_string())?;
            let dev = sh("losetup", &["--find", "--show", image.to_str().unwrap()])?;
            d.loops.push(dev);
            Ok(())
        };
        for i in 0..count {
            if let Err(e) = add(i) {
                eprintln!("SKIPPED {}: {}", name, e);
                return None;
            }
        }
        Some(d)
    }

    fn image(&self, i: usize) -> PathBuf {
        self.dir.join(format!("disk{}", i))
    }

    fn path(&self, p: &str) -> String {
        self.dir.join("mnt").join(p).to_str().unwrap().to_string()
    }

    fn mount(&self, name: &str) -> bool {
        match sh("mount", &["-t", "btrfs", &self.loops[0], &self.path("")]) {
            Ok(_) => true,
            Err(e) => {
                eprintln!("SKIPPED {}: {}", name, e);
                false
            }
        }
    }
}

impl Drop for Disks {
    fn drop(&mut self) {
        let _ = sh("umount", &[&self.path("")]);
        for l in &self.loops {
            let _ = sh("losetup", &["-d", l]);
        }
        let _ = fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn damaged_data_is_repaired_from_the_mirror() {
    let name = "damaged_data_is_repaired_from_the_mirror";
    let Some(d) = Disks::new(name, 2) else { return };
    assert!(!btrfs(&["create", &d.loops[0], "--raid1"]).status.success());
    ok(&[
        "create",
        &d.loops[0],
        &d.loops[1],
        "--raid1",
        "--label",
        "pool",
    ]);
    // A device that holds something is not overwritten.
    assert!(!btrfs(&["create", &d.loops[0]]).status.success());
    if !d.mount(name) {
        return;
    }
    let content: Vec<u8> = (0..8 * MB).map(|i| (i * 7 % 251) as u8).collect();
    fs::write(d.path("film"), &content).unwrap();
    sh("umount", &[&d.path("")]).unwrap();

    // Destroy the file's data on the second disk only.
    let disk = OpenOptions::new()
        .read(true)
        .write(true)
        .open(&d.loops[1])
        .unwrap();
    let mut destroyed = 0;
    let mut block = vec![0u8; 4096];
    for at in (MB..250 * MB).step_by(4096) {
        disk.read_exact_at(&mut block, at).unwrap();
        // Parts of the file, recognised by its pattern.
        let pattern = block
            .windows(2)
            .all(|w| (w[0] as u32 + 7) % 251 == w[1] as u32);
        if pattern {
            disk.write_all_at(&[0xEE; 4096], at).unwrap();
            destroyed += 1;
        }
    }
    assert!(destroyed > 1000, "{}", destroyed);
    disk.sync_all().unwrap();
    drop(disk);

    assert!(d.mount(name));
    let report = ok(&["scrub", &d.path("")]);
    let report: serde_json::Value = serde_json::from_str(&report).unwrap();
    assert_eq!(report["not_repairable"], 0);
    assert!(report["repaired"].as_u64().unwrap() > 1000, "{}", report);
    assert!(fs::read(d.path("film")).unwrap() == content);
    // The damage is remembered, and a second run finds nothing more.
    assert!(!btrfs(&["health", &d.path("")]).status.success());
    let report = ok(&["scrub", &d.path("")]);
    assert!(report.contains("\"repaired\": 0"), "{}", report);
}

#[test]
fn a_single_disk_can_get_a_mirror_while_in_use() {
    let name = "a_single_disk_can_get_a_mirror_while_in_use";
    let Some(d) = Disks::new(name, 2) else { return };
    ok(&["create", &d.loops[0]]);
    if !d.mount(name) {
        return;
    }
    fs::write(d.path("file"), "precious").unwrap();
    ok(&["add-mirror", &d.path(""), &d.loops[1]]);
    let usage = sh("btrfs", &["filesystem", "df", &d.path("")]).unwrap();
    assert!(usage.contains("Data, RAID1") && usage.contains("Metadata, RAID1"));
    // Works with the first disk gone.
    sh("umount", &[&d.path("")]).unwrap();
    let second = &d.loops[1];
    sh("btrfs", &["device", "scan", "--forget", &d.loops[0]]).unwrap();
    sh("losetup", &["-d", &d.loops[0]]).unwrap();
    sh(
        "mount",
        &["-t", "btrfs", "-o", "degraded", second, &d.path("")],
    )
    .unwrap();
    assert_eq!(fs::read_to_string(d.path("file")).unwrap(), "precious");
}

#[test]
fn snapshots_share_data_and_can_be_restored() {
    let name = "snapshots_share_data_and_can_be_restored";
    let Some(d) = Disks::new(name, 1) else { return };
    ok(&["create", &d.loops[0]]);
    if !d.mount(name) {
        return;
    }
    let subvolumes = ok(&["layout", &d.path("")]);
    assert!(subvolumes.contains("@home") && subvolumes.contains("@snapshots"));
    let home = d.path("@home");
    let big: Vec<u8> = (0..60 * MB).map(|i| (i ^ (i >> 9)) as u8).collect();
    fs::write(format!("{}/big", home), &big).unwrap();
    fs::write(format!("{}/note", home), "before").unwrap();
    for i in 0..6 {
        ok(&["snapshot", &home, "--name", &format!("s{}", i)]);
    }
    // Seven times 60 MB would not fit on a disk of 256 MB.
    sh("sync", &["-f", &home]).unwrap();
    assert!(!btrfs(&["snapshot", &home, "--name", "s1"]).status.success());
    assert!(!btrfs(&["snapshot", &home, "--name", "../x"])
        .status
        .success());
    let first = d.path("@snapshots/@home/s0");
    assert!(fs::write(format!("{}/note", first), "x").is_err());

    fs::write(format!("{}/note", home), "after").unwrap();
    fs::remove_file(format!("{}/big", home)).unwrap();
    ok(&["rollback", &home, "s0"]);
    assert_eq!(
        fs::read_to_string(format!("{}/note", home)).unwrap(),
        "before"
    );
    assert!(fs::read(format!("{}/big", home)).unwrap() == big);
    fs::write(format!("{}/note", home), "writable again").unwrap();

    // Automatic snapshots replace older automatic ones, and only those.
    for _ in 0..3 {
        ok(&["snapshot", &home, "--keep", "2"]);
        std::thread::sleep(std::time::Duration::from_millis(1100));
    }
    let list = ok(&["snapshots", &home]);
    assert_eq!(list.matches("auto-").count(), 2);
    assert_eq!(list.matches("\"s").count(), 6);
}

#[test]
fn compression_saves_space() {
    let name = "compression_saves_space";
    let Some(d) = Disks::new(name, 1) else { return };
    ok(&["create", &d.loops[0]]);
    if !d.mount(name) {
        return;
    }
    fs::create_dir(d.path("docs")).unwrap();
    fs::write(d.path("docs/old"), "the same words again ".repeat(500_000)).unwrap();
    sh("sync", &["-f", &d.path("")]).unwrap();
    ok(&["compress", &d.path("docs"), "zstd"]);
    fs::write(d.path("docs/new"), "other words again ".repeat(500_000)).unwrap();
    sh("sync", &["-f", &d.path("")]).unwrap();
    for file in ["docs/old", "docs/new"] {
        let extents = sh("filefrag", &["-v", &d.path(file)]).unwrap();
        assert!(extents.contains("encoded"), "{}: {}", file, extents);
    }
    assert!(!btrfs(&["compress", &d.path("docs"), "zstd;id"])
        .status
        .success());
}

#[test]
fn schedule_writes_valid_enabled_units() {
    let root = std::env::temp_dir().join(format!("halalfs-units-{}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    let r = root.to_str().unwrap();
    ok(&[
        "schedule",
        "/mnt/pool/@home",
        "/",
        "--keep",
        "7",
        "--target-root",
        r,
        "--binary",
        BIN,
    ]);
    let units = root.join("etc/systemd/system");
    let service = fs::read_to_string(units.join("halalfs-snapshot.service")).unwrap();
    assert!(service.contains("btrfs snapshot /mnt/pool/@home --keep 7"));
    for unit in ["halalfs-snapshot.timer", "halalfs-scrub.timer"] {
        assert!(units.join("timers.target.wants").join(unit).is_symlink());
        match Command::new("systemd-analyze")
            .args(["verify", "--man=no"])
            .arg(units.join(unit))
            .output()
        {
            Ok(o) => assert!(!text(&o).contains("halalfs-"), "{}", text(&o)),
            Err(e) => eprintln!("SKIPPED unit check: {}", e),
        }
    }
    assert!(!btrfs(&["schedule", "/a\nb", "/", "--target-root", r])
        .status
        .success());
    fs::remove_dir_all(&root).unwrap();
}
