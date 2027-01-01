//! Automatic updates through a systemd timer.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const SERVICE: &str = "halalpkg-update.service";
const TIMER: &str = "halalpkg-update.timer";

pub struct ScheduleOptions {
    pub calendar: String,
    /// Root that the timer will update. Normally `/`.
    pub target_root: String,
    pub limit_kbps: u64,
    pub binary: String,
}

/// `OnCalendar` text comes from the user and ends up in a unit file, so only
/// the characters that systemd calendar expressions use are let through.
fn valid_calendar(expr: &str) -> bool {
    !expr.trim().is_empty()
        && expr.len() <= 128
        && expr
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || " *-:,./~+_".contains(c))
}

fn valid_unit_path(path: &str) -> bool {
    path.starts_with('/')
        && !path.contains("..")
        && path
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "/._-+".contains(c))
}

pub fn render_units(opts: &ScheduleOptions) -> Result<(String, String), String> {
    if !valid_calendar(&opts.calendar) {
        return Err("Invalid calendar expression".into());
    }
    for p in [&opts.target_root, &opts.binary] {
        if !valid_unit_path(p) {
            return Err(format!("Path '{}' is not safe for a unit file", p));
        }
    }
    let limit = if opts.limit_kbps > 0 {
        format!(" --limit-kbps {}", opts.limit_kbps)
    } else {
        String::new()
    };
    let service = format!(
        "[Unit]\n\
         Description=Halal OS package updates\n\
         Wants=network-online.target\n\
         After=network-online.target\n\
         # Nothing to do until someone adds a repository\n\
         ConditionPathExists={}\n\n\
         [Service]\n\
         Type=oneshot\n\
         ExecStart={} update --root {}{} --json\n\
         Nice=10\n\
         IOSchedulingClass=idle\n\
         NoNewPrivileges=yes\n\
         PrivateTmp=yes\n\
         ProtectHome=yes\n",
        Path::new(&opts.target_root)
            .join("etc/halalpkg/repos.json")
            .display(),
        opts.binary,
        opts.target_root,
        limit
    );
    let timer = format!(
        "[Unit]\n\
         Description=Check for Halal OS package updates\n\n\
         [Timer]\n\
         OnCalendar={}\n\
         RandomizedDelaySec=30min\n\
         Persistent=true\n\n\
         [Install]\n\
         WantedBy=timers.target\n",
        opts.calendar
    );
    Ok((service, timer))
}

fn unit_dir(root: &Path) -> PathBuf {
    root.join("etc/systemd/system")
}

fn reload(root: &Path, args: &[&str]) -> Result<(), String> {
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

/// Writes both units and enables the timer, the same way `systemctl enable` does.
pub fn install(root: &Path, opts: &ScheduleOptions) -> Result<Vec<PathBuf>, String> {
    let (service, timer) = render_units(opts)?;
    let dir = unit_dir(root);
    let wants = dir.join("timers.target.wants");
    fs::create_dir_all(&wants).map_err(|e| e.to_string())?;
    let (service_path, timer_path) = (dir.join(SERVICE), dir.join(TIMER));
    crate::write_atomic(&service_path, service.as_bytes())?;
    crate::write_atomic(&timer_path, timer.as_bytes())?;
    let link = wants.join(TIMER);
    let _ = fs::remove_file(&link);
    #[cfg(unix)]
    std::os::unix::fs::symlink(Path::new("/etc/systemd/system").join(TIMER), &link)
        .map_err(|e| e.to_string())?;
    #[cfg(not(unix))]
    return Err("systemd timers need Linux".into());
    reload(root, &["daemon-reload"])?;
    reload(root, &["restart", TIMER])?;
    Ok(vec![service_path, timer_path, link])
}

pub fn remove(root: &Path) -> Result<(), String> {
    let dir = unit_dir(root);
    if !dir.join(TIMER).exists() {
        return Err("No update schedule is installed".into());
    }
    reload(root, &["stop", TIMER])?;
    for p in [
        dir.join("timers.target.wants").join(TIMER),
        dir.join(TIMER),
        dir.join(SERVICE),
    ] {
        match fs::remove_file(&p) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("{}: {}", p.display(), e)),
        }
    }
    reload(root, &["daemon-reload"])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn options(calendar: &str) -> ScheduleOptions {
        ScheduleOptions {
            calendar: calendar.into(),
            target_root: "/".into(),
            limit_kbps: 512,
            binary: "/usr/local/bin/halalpkg".into(),
        }
    }

    #[test]
    fn unit_text_cannot_be_injected() {
        assert!(render_units(&options("daily\nExecStart=/bin/sh")).is_err());
        assert!(render_units(&options("")).is_err());
        let mut o = options("daily");
        o.target_root = "/mnt; rm -rf /".into();
        assert!(render_units(&o).is_err());
        let (service, timer) = render_units(&options("Mon..Fri 03:30")).unwrap();
        assert!(service.contains("update --root / --limit-kbps 512 --json"));
        assert!(timer.contains("OnCalendar=Mon..Fri 03:30"));
    }
}
