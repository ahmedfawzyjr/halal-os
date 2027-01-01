//! systemd units that run scans on a schedule and keep protection active.

use std::fs;
use std::os::unix::fs::{symlink, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::process::Command;

/// The unit's text and the target that starts it.
struct Unit {
    name: &'static str,
    text: String,
    wanted_by: Option<&'static str>,
}

const SCAN_SERVICE: &str = "halalguard-scan.service";
const SCAN_TIMER: &str = "halalguard-scan.timer";
const REALTIME: &str = "halalguard-realtime.service";
const RANSOMWARE: &str = "halalguard-ransomware.service";
const STATE: &str = "/var/lib/halal-security";

/// The expression ends up in a unit file, so only the characters that
/// calendar expressions use are let through.
fn check_calendar(expr: &str) -> Result<(), String> {
    let ok = !expr.trim().is_empty()
        && expr.len() <= 128
        && expr
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || " *-:,./~+_".contains(c));
    if ok {
        Ok(())
    } else {
        Err("Invalid calendar expression".into())
    }
}

fn check_path(path: &str) -> Result<(), String> {
    let ok = path.starts_with('/')
        && !path.split('/').any(|p| p == "..")
        && path
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "/._-+".contains(c));
    if ok {
        Ok(())
    } else {
        Err(format!("Path '{}' is not safe for a unit file", path))
    }
}

/// Text of the scan service and its timer.
pub fn scan_units(dir: &str, calendar: &str, binary: &str) -> Result<(String, String), String> {
    check_calendar(calendar)?;
    check_path(dir)?;
    check_path(binary)?;
    let service = format!(
        "[Unit]\n\
         Description=HalalGuard malware scan\n\n\
         [Service]\n\
         Type=oneshot\n\
         ExecStart={} --scan {} --json\n\
         # 2 means that something was found; the journal has the report.\n\
         SuccessExitStatus=2\n\
         Nice=15\n\
         IOSchedulingClass=idle\n\
         NoNewPrivileges=yes\n\
         ProtectSystem=strict\n\
         ProtectHome=read-only\n\
         PrivateNetwork=yes\n",
        binary, dir
    );
    let timer = format!(
        "[Unit]\n\
         Description=Scheduled HalalGuard malware scan\n\n\
         [Timer]\n\
         OnCalendar={}\n\
         Persistent=true\n\
         RandomizedDelaySec=10min\n\n\
         [Install]\n\
         WantedBy=timers.target\n",
        calendar
    );
    Ok((service, timer))
}

fn daemon(description: &str, command: &str) -> String {
    format!(
        "[Unit]\n\
         Description={}\n\n\
         [Service]\n\
         ExecStart={}\n\
         Restart=on-failure\n\
         RestartSec=5\n\
         StateDirectory=halal-security\n\
         StateDirectoryMode=0700\n\
         NoNewPrivileges=yes\n\
         PrivateNetwork=yes\n\n\
         [Install]\n\
         WantedBy=multi-user.target\n",
        description, command
    )
}

fn write_unit(path: &Path, text: &str) -> Result<(), String> {
    let tmp = path.with_extension(format!("tmp{}", std::process::id()));
    let _ = fs::remove_file(&tmp);
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o644)
        .open(&tmp)
        .and_then(|mut f| std::io::Write::write_all(&mut f, text.as_bytes()))
        .and_then(|_| fs::rename(&tmp, path))
        .map_err(|e| format!("{}: {}", path.display(), e))
}

fn systemctl(root: &Path, args: &[&str]) -> Result<(), String> {
    // Only the running system has a systemd to talk to.
    if root != Path::new("/") || !Path::new("/run/systemd/system").exists() {
        return Ok(());
    }
    let status = Command::new("systemctl")
        .args(args)
        .status()
        .map_err(|e| format!("systemctl: {}", e))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("systemctl {} failed", args.join(" ")))
    }
}

fn install(root: &Path, units: &[Unit]) -> Result<Vec<PathBuf>, String> {
    let dir = root.join("etc/systemd/system");
    fs::create_dir_all(&dir).map_err(|e| format!("{}: {}", dir.display(), e))?;
    let mut written = Vec::new();
    for u in units {
        let path = dir.join(u.name);
        write_unit(&path, &u.text)?;
        written.push(path);
        // The same link that `systemctl enable` makes.
        if let Some(target) = u.wanted_by {
            let wants = dir.join(format!("{}.wants", target));
            fs::create_dir_all(&wants).map_err(|e| e.to_string())?;
            let link = wants.join(u.name);
            let _ = fs::remove_file(&link);
            symlink(Path::new("/etc/systemd/system").join(u.name), &link)
                .map_err(|e| format!("{}: {}", link.display(), e))?;
            written.push(link);
        }
    }
    systemctl(root, &["daemon-reload"])?;
    for u in units.iter().filter(|u| u.wanted_by.is_some()) {
        systemctl(root, &["restart", u.name])?;
    }
    Ok(written)
}

pub fn install_scan(
    root: &Path,
    dir: &str,
    calendar: &str,
    binary: &str,
) -> Result<Vec<PathBuf>, String> {
    let (service, timer) = scan_units(dir, calendar, binary)?;
    install(
        root,
        &[
            Unit {
                name: SCAN_SERVICE,
                text: service,
                wanted_by: None,
            },
            Unit {
                name: SCAN_TIMER,
                text: timer,
                wanted_by: Some("timers.target"),
            },
        ],
    )
}

/// Real-time scanning of `dirs` and new removable media, and the ransomware
/// guard for the same directories.
pub fn install_protection(
    root: &Path,
    dirs: &[String],
    binary: &str,
) -> Result<Vec<PathBuf>, String> {
    if dirs.is_empty() {
        return Err("Name at least one directory to protect".into());
    }
    check_path(binary)?;
    for d in dirs {
        check_path(d)?;
    }
    let dirs = dirs.join(" ");
    install(
        root,
        &[
            Unit {
                name: REALTIME,
                text: daemon(
                    "HalalGuard real-time malware scanner",
                    &format!(
                        "{} --realtime {} --removable --quarantine-dir {}/quarantine",
                        binary, dirs, STATE
                    ),
                ),
                wanted_by: Some("multi-user.target"),
            },
            Unit {
                name: RANSOMWARE,
                text: daemon(
                    "HalalGuard ransomware guard",
                    &format!("{} --ransomware-guard {}", binary, dirs),
                ),
                wanted_by: Some("multi-user.target"),
            },
        ],
    )
}

pub fn remove(root: &Path) -> Result<Vec<PathBuf>, String> {
    let dir = root.join("etc/systemd/system");
    let mut removed = Vec::new();
    for (name, target) in [
        (SCAN_TIMER, "timers.target"),
        (SCAN_SERVICE, "multi-user.target"),
        (REALTIME, "multi-user.target"),
        (RANSOMWARE, "multi-user.target"),
    ] {
        if dir.join(name).exists() {
            systemctl(root, &["stop", name])?;
        }
        for p in [
            dir.join(format!("{}.wants", target)).join(name),
            dir.join(name),
        ] {
            match fs::remove_file(&p) {
                Ok(()) => removed.push(p),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(format!("{}: {}", p.display(), e)),
            }
        }
    }
    systemctl(root, &["daemon-reload"])?;
    Ok(removed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unit_text_cannot_be_injected() {
        let bin = "/usr/local/bin/halal-security";
        assert!(scan_units("/home", "daily\nExecStart=/bin/sh", bin).is_err());
        assert!(scan_units("/home; rm -rf /", "daily", bin).is_err());
        assert!(scan_units("/home/%u", "daily", bin).is_err());
        assert!(scan_units("/home/../etc", "daily", bin).is_err());
        let (_, timer) = scan_units("/home", "Mon..Fri 03:30", bin).unwrap();
        assert!(timer.contains("OnCalendar=Mon..Fri 03:30"));
    }
}
