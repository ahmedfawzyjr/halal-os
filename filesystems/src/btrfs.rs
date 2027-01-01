//! Btrfs volumes: creation with mirroring, subvolumes, snapshots with restore,
//! compression, and repair of damaged data from the mirror.
//!
//! The work is done by `btrfs` and `mkfs.btrfs`. Arguments are never passed
//! through a shell.

use crate::flag_val;
use crate::store::{now_unix, write_atomic};
use serde::Serialize;
use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::{symlink, MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const HELP: &str = "\
halalfs btrfs create DEVICE... [--raid1] [--label L]
halalfs btrfs layout MOUNT
halalfs btrfs subvolumes MOUNT
halalfs btrfs add-mirror MOUNT DEVICE
halalfs btrfs snapshot SUBVOLUME [--name N] [--keep COUNT] [--dir D]
halalfs btrfs snapshots SUBVOLUME [--dir D]
halalfs btrfs delete-snapshot SUBVOLUME NAME [--dir D]
halalfs btrfs rollback SUBVOLUME NAME [--dir D]
halalfs btrfs compress PATH zstd|lzo|zlib|none
halalfs btrfs scrub MOUNT
halalfs btrfs health MOUNT
halalfs btrfs schedule SUBVOLUME MOUNT [--keep COUNT] [--target-root R] [--binary B]";

/// The same names that the installer and Snapper setups use.
const LAYOUT: [&str; 4] = ["@", "@home", "@snapshots", "@var_log"];
/// The inode number of every subvolume's top directory.
const SUBVOLUME_INODE: u64 = 256;
/// Only snapshots with this prefix are removed by `--keep`.
const AUTO_PREFIX: &str = "auto-";

fn run_tool(program: &str, args: &[&str]) -> Result<String, String> {
    let out = Command::new(program)
        .args(args)
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("Cannot run {} (package btrfs-progs): {}", program, e))?;
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    if out.status.success() {
        return Ok(text);
    }
    Err(format!(
        "{} {}: {}",
        program,
        args.first().unwrap_or(&""),
        String::from_utf8_lossy(&out.stderr).trim()
    ))
}

/// Text for a tool's argument. An absolute path cannot be taken for an option.
fn real(path: &str) -> Result<String, String> {
    Path::new(path)
        .canonicalize()
        .map_err(|e| format!("{}: {}", path, e))?
        .into_os_string()
        .into_string()
        .map_err(|_| format!("{} is not valid text", path))
}

fn print_json(value: &impl Serialize) -> Result<(), String> {
    let text = serde_json::to_string_pretty(value).map_err(|e| e.to_string())?;
    println!("{}", text);
    Ok(())
}

fn valid_name(name: &str) -> Result<(), String> {
    let ok = !name.is_empty()
        && name.len() <= 100
        && !name.starts_with(['.', '-'])
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._-:@".contains(c));
    if ok {
        Ok(())
    } else {
        Err(format!("'{}' is not a valid name", name))
    }
}

pub fn run(args: &[String]) -> Result<(), String> {
    const VALUES: [&str; 6] = [
        "--label",
        "--name",
        "--keep",
        "--dir",
        "--target-root",
        "--binary",
    ];
    let mut operands = Vec::new();
    let mut rest = args[1..].iter();
    while let Some(a) = rest.next() {
        if VALUES.contains(&a.as_str()) {
            rest.next().ok_or_else(|| format!("{} needs a value", a))?;
        } else if !a.starts_with("--") {
            operands.push(a.as_str());
        }
    }
    let keep = flag_val(args, "--keep")
        .map(|v| v.parse::<usize>())
        .transpose()
        .map_err(|_| "--keep needs a number")?;
    let dir = flag_val(args, "--dir");
    let dir = dir.as_deref();
    match (args[0].as_str(), operands.as_slice()) {
        ("create", devices) if !devices.is_empty() => create(
            devices,
            args.iter().any(|a| a == "--raid1"),
            flag_val(args, "--label").as_deref(),
        ),
        ("layout", [mount]) => layout(mount),
        ("subvolumes", [mount]) => print_json(&subvolumes(mount)?),
        ("add-mirror", [mount, device]) => add_mirror(mount, device),
        ("snapshot", [subvolume]) => {
            let name = flag_val(args, "--name");
            snapshot(subvolume, name.as_deref(), keep, dir)
        }
        ("snapshots", [subvolume]) => print_json(&snapshots(&snapshot_dir(subvolume, dir)?)?),
        ("delete-snapshot", [subvolume, name]) => {
            delete_snapshot(&snapshot_dir(subvolume, dir)?, name)
        }
        ("rollback", [subvolume, name]) => rollback(subvolume, name, dir),
        ("compress", [path, algorithm]) => compress(path, algorithm),
        ("scrub", [mount]) => scrub(mount),
        ("health", [mount]) => health(mount),
        ("schedule", [subvolume, mount]) => schedule(
            Path::new(&flag_val(args, "--target-root").unwrap_or_else(|| "/".into())),
            subvolume,
            mount,
            keep.unwrap_or(14),
            &flag_val(args, "--binary").unwrap_or_else(|| "/usr/local/bin/halalfs".into()),
        ),
        _ => Err(format!("Usage:\n{}", HELP)),
    }
}

/// Makes a new file system. `mkfs.btrfs` refuses devices that already hold
/// one, and we do not pass the option that would override this.
fn create(devices: &[&str], raid1: bool, label: Option<&str>) -> Result<(), String> {
    if raid1 && devices.len() < 2 {
        return Err("RAID 1 needs at least two devices".into());
    }
    let devices = devices
        .iter()
        .map(|d| real(d))
        .collect::<Result<Vec<_>, _>>()?;
    let mut args = vec!["--quiet", "--checksum", "sha256"];
    if raid1 {
        args.extend(["--data", "raid1", "--metadata", "raid1"]);
    }
    if let Some(l) = label {
        valid_name(l)?;
        args.extend(["--label", l]);
    }
    args.extend(devices.iter().map(String::as_str));
    run_tool("mkfs.btrfs", &args)?;
    println!("Created a Btrfs volume on {}", devices.join(", "));
    Ok(())
}

fn layout(mount: &str) -> Result<(), String> {
    let mount = real(mount)?;
    for name in LAYOUT {
        let path = format!("{}/{}", mount, name);
        if !is_subvolume(Path::new(&path)) {
            run_tool("btrfs", &["subvolume", "create", &path])?;
        }
    }
    print_json(&subvolumes(&mount)?)
}

fn is_subvolume(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.is_dir() && m.ino() == SUBVOLUME_INODE)
}

/// Paths of all subvolumes, from the top of the volume.
fn subvolumes(mount: &str) -> Result<Vec<String>, String> {
    let text = run_tool("btrfs", &["subvolume", "list", &real(mount)?])?;
    Ok(text
        .lines()
        .filter_map(|l| l.split_once(" path ").map(|(_, p)| p.to_string()))
        .collect())
}

/// Turns a volume on one device into a mirrored one while it is in use.
fn add_mirror(mount: &str, device: &str) -> Result<(), String> {
    let (mount, device) = (real(mount)?, real(device)?);
    run_tool("btrfs", &["device", "add", &device, &mount])?;
    run_tool(
        "btrfs",
        &[
            "balance",
            "start",
            "-dconvert=raid1",
            "-mconvert=raid1",
            &mount,
        ],
    )?;
    println!("{} now mirrors {}", device, mount);
    Ok(())
}

/// Snapshots of `/pool/@home` are in `/pool/@snapshots/@home`, outside of the
/// subvolume, so that a rollback does not take them away.
fn snapshot_dir(subvolume: &str, dir: Option<&str>) -> Result<PathBuf, String> {
    if let Some(d) = dir {
        return Ok(PathBuf::from(d));
    }
    let real = PathBuf::from(real(subvolume)?);
    match (real.parent(), real.file_name()) {
        (Some(parent), Some(name)) => Ok(parent.join("@snapshots").join(name)),
        _ => Err("Name the folder for snapshots of / with --dir".into()),
    }
}

fn snapshot(
    subvolume: &str,
    name: Option<&str>,
    keep: Option<usize>,
    dir: Option<&str>,
) -> Result<(), String> {
    let source = real(subvolume)?;
    if !is_subvolume(Path::new(&source)) {
        return Err(format!("{} is not a Btrfs subvolume", subvolume));
    }
    let dir = snapshot_dir(subvolume, dir)?;
    fs::create_dir_all(&dir).map_err(|e| format!("{}: {}", dir.display(), e))?;
    let name = name.map_or_else(|| format!("{}{}", AUTO_PREFIX, now_unix()), String::from);
    valid_name(&name)?;
    let target = dir.join(&name);
    // `btrfs` would put the snapshot inside an existing folder.
    if target.symlink_metadata().is_ok() {
        return Err(format!("The snapshot '{}' exists already", name));
    }
    let target = target.to_str().ok_or("The path is not valid text")?;
    run_tool("btrfs", &["subvolume", "snapshot", "-r", &source, target])?;
    println!("Created {}", target);
    if let Some(keep) = keep {
        let mut auto: Vec<(u64, String)> = snapshots(&dir)?
            .into_iter()
            .filter_map(|n| Some((n.strip_prefix(AUTO_PREFIX)?.parse().ok()?, n)))
            .collect();
        auto.sort();
        let excess = auto.len().saturating_sub(keep.max(1));
        for (_, old) in &auto[..excess] {
            delete_snapshot(&dir, old)?;
        }
    }
    Ok(())
}

fn snapshots(dir: &Path) -> Result<Vec<String>, String> {
    let entries = match fs::read_dir(dir) {
        Ok(e) => e,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("{}: {}", dir.display(), e)),
    };
    let mut names: Vec<String> = entries
        .flatten()
        .filter(|e| is_subvolume(&e.path()))
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    Ok(names)
}

fn find_snapshot(dir: &Path, name: &str) -> Result<String, String> {
    valid_name(name)?;
    let path = dir.join(name);
    if !is_subvolume(&path) {
        return Err(format!("There is no snapshot '{}'", name));
    }
    real(path.to_str().ok_or("The path is not valid text")?)
}

fn delete_snapshot(dir: &Path, name: &str) -> Result<(), String> {
    let path = find_snapshot(dir, name)?;
    run_tool("btrfs", &["subvolume", "delete", &path])?;
    println!("Deleted {}", path);
    Ok(())
}

/// Puts a snapshot's content in place of the subvolume. The former content
/// stays next to it under another name.
fn rollback(subvolume: &str, name: &str, dir: Option<&str>) -> Result<(), String> {
    let current = real(subvolume)?;
    let snapshot = find_snapshot(&snapshot_dir(subvolume, dir)?, name)?;
    if !is_subvolume(Path::new(&current)) {
        return Err(format!("{} is not a Btrfs subvolume", subvolume));
    }
    let mounted = fs::read_to_string("/proc/self/mountinfo")
        .map_err(|e| e.to_string())?
        .lines()
        .any(|l| l.split(' ').nth(4) == Some(current.as_str()));
    if mounted {
        return Err(format!(
            "{} is a mount point. Mount the top of the volume (subvolid=5) elsewhere and roll \
             back the subvolume there.",
            current
        ));
    }
    let now = now_unix();
    let fresh = format!("{}.new-{}", current, now);
    let former = format!("{}.before-{}", current, now);
    run_tool("btrfs", &["subvolume", "snapshot", &snapshot, &fresh])?;
    let swapped = fs::rename(&current, &former).and_then(|_| {
        fs::rename(&fresh, &current).inspect_err(|_| {
            // Put the former content back, so that the name never stays empty.
            let _ = fs::rename(&former, &current);
        })
    });
    if let Err(e) = swapped {
        let _ = run_tool("btrfs", &["subvolume", "delete", &fresh]);
        return Err(format!("{}: {}", current, e));
    }
    println!("Rolled back. The former content is in {}", former);
    Ok(())
}

/// Sets the compression for new data and compresses what is there.
fn compress(path: &str, algorithm: &str) -> Result<(), String> {
    let path = real(path)?;
    if !["zstd", "lzo", "zlib", "none"].contains(&algorithm) {
        return Err(format!("Unknown compression '{}'", algorithm));
    }
    run_tool(
        "btrfs",
        &["property", "set", &path, "compression", algorithm],
    )?;
    if algorithm != "none" {
        let option = format!("-c{}", algorithm);
        run_tool("btrfs", &["filesystem", "defragment", "-r", &option, &path])?;
    }
    println!("Compression of {}: {}", path, algorithm);
    Ok(())
}

/// Values of `key:   number` lines.
fn counters(text: &str) -> BTreeMap<String, u64> {
    text.lines()
        .filter_map(|l| {
            let (key, value) = l.rsplit_once([':', ' '])?;
            let key = key.trim().trim_end_matches(':').trim();
            Some((key.to_string(), value.trim().parse().ok()?))
        })
        .collect()
}

/// Checks all data against its checksums. Damaged blocks are replaced by
/// their good copy if the volume is mirrored.
fn scrub(mount: &str) -> Result<(), String> {
    let mount = real(mount)?;
    let out = Command::new("btrfs")
        .args(["scrub", "start", "-B", "-R", &mount])
        .env("LC_ALL", "C")
        .output()
        .map_err(|e| format!("Cannot run btrfs (package btrfs-progs): {}", e))?;
    let found = counters(&String::from_utf8_lossy(&out.stdout));
    let get = |k: &str| found.get(k).copied();
    // 3 means that there were errors that could not be repaired.
    let (Some(corrected), Some(lost)) = (get("corrected_errors"), get("uncorrectable_errors"))
    else {
        return Err(format!(
            "The scrub failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    };
    print_json(&serde_json::json!({
        "data_bytes_checked": get("data_bytes_scrubbed"),
        "checksum_errors": get("csum_errors"),
        "repaired": corrected,
        "not_repairable": lost,
    }))?;
    if lost > 0 {
        return Err(format!("{} error(s) could not be repaired", lost));
    }
    Ok(())
}

/// Error counters of each device. Fails if any is not zero.
fn health(mount: &str) -> Result<(), String> {
    let stats = counters(&run_tool("btrfs", &["device", "stats", &real(mount)?])?);
    print_json(&stats)?;
    if stats.values().any(|v| *v > 0) {
        return Err("A device has reported errors".into());
    }
    Ok(())
}

/// Installs a daily snapshot and a monthly repair run.
fn schedule(
    root: &Path,
    subvolume: &str,
    mount: &str,
    keep: usize,
    binary: &str,
) -> Result<(), String> {
    for p in [subvolume, mount, binary] {
        let ok = p.starts_with('/')
            && !p.split('/').any(|c| c == "..")
            && p.chars()
                .all(|c| c.is_ascii_alphanumeric() || "/._-+@".contains(c));
        if !ok {
            return Err(format!("Path '{}' is not safe for a unit file", p));
        }
    }
    let dir = root.join("etc/systemd/system");
    let wants = dir.join("timers.target.wants");
    fs::create_dir_all(&wants).map_err(|e| format!("{}: {}", wants.display(), e))?;
    let jobs = [
        (
            "halalfs-snapshot",
            "Btrfs snapshot",
            format!("btrfs snapshot {} --keep {}", subvolume, keep),
            "daily",
        ),
        (
            "halalfs-scrub",
            "Btrfs check and repair",
            format!("btrfs scrub {}", mount),
            "monthly",
        ),
    ];
    for (name, description, command, calendar) in &jobs {
        let service = format!(
            "[Unit]\nDescription={}\n\n[Service]\nType=oneshot\nExecStart={} {}\n\
             Nice=15\nIOSchedulingClass=idle\n",
            description, binary, command
        );
        let timer = format!(
            "[Unit]\nDescription={} ({})\n\n[Timer]\nOnCalendar={}\nPersistent=true\n\
             RandomizedDelaySec=1h\n\n[Install]\nWantedBy=timers.target\n",
            description, calendar, calendar
        );
        for (kind, text) in [("service", service), ("timer", timer)] {
            let path = dir.join(format!("{}.{}", name, kind));
            write_atomic(&path, text.as_bytes())?;
            fs::set_permissions(&path, fs::Permissions::from_mode(0o644))
                .map_err(|e| e.to_string())?;
        }
        let file = format!("{}.timer", name);
        let link = wants.join(&file);
        let _ = fs::remove_file(&link);
        symlink(Path::new("/etc/systemd/system").join(&file), &link)
            .map_err(|e| format!("{}: {}", link.display(), e))?;
    }
    if root == Path::new("/") && Path::new("/run/systemd/system").exists() {
        run_tool("systemctl", &["daemon-reload"])?;
        for (name, ..) in &jobs {
            run_tool("systemctl", &["restart", &format!("{}.timer", name)])?;
        }
    }
    println!("Installed a daily snapshot and a monthly repair run");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counters_are_read_from_both_tools() {
        let scrub = counters("Starting scrub\n\tcsum_errors: 16\n\tcorrected_errors: 16\n");
        assert_eq!(scrub["corrected_errors"], 16);
        let stats = counters("[/dev/loop0].write_io_errs    0\n[/dev/loop0].corruption_errs  3\n");
        assert_eq!(stats["[/dev/loop0].corruption_errs"], 3);
    }

    #[test]
    fn names_cannot_be_paths_or_options() {
        for bad in ["", "../x", "-f", ".x", "a/b", "a b"] {
            assert!(valid_name(bad).is_err(), "{}", bad);
        }
        assert!(valid_name("before-update_2").is_ok());
    }
}
