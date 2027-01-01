//! A cgroup v2 group per app, for CPU and memory limits and so that firewall
//! rules can name the app.

use std::ffi::CString;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

/// Group below which all app groups are created.
const APPS_GROUP: &str = "halal-apps";
const CPU_PERIOD_US: u64 = 100_000;

pub struct AppCgroup {
    pub path: PathBuf,
    /// Limits that could not be set, as text for the user.
    pub problems: Vec<String>,
}

/// Where the cgroup v2 tree is mounted.
fn mount_point() -> Option<PathBuf> {
    let info = fs::read_to_string("/proc/self/mountinfo").ok()?;
    info.lines().find_map(|line| {
        let (left, right) = line.split_once(" - ")?;
        (right.split(' ').next()? == "cgroup2")
            .then(|| left.split(' ').nth(4).map(PathBuf::from))
            .flatten()
    })
}

fn writable(path: &Path) -> bool {
    CString::new(path.as_os_str().as_bytes())
        .is_ok_and(|p| unsafe { libc::access(p.as_ptr(), libc::W_OK) } == 0)
}

/// The group that apps started by this user can go in. Root uses the top of
/// the tree. Others use the highest group that systemd delegated to them.
fn base() -> Option<PathBuf> {
    let mount = mount_point()?;
    if unsafe { libc::geteuid() } == 0 {
        return writable(&mount.join("cgroup.procs")).then_some(mount);
    }
    let own = fs::read_to_string("/proc/self/cgroup").ok()?;
    let own = own.lines().find_map(|l| l.strip_prefix("0::/"))?;
    let mut best = None;
    let mut dir = mount.join(own);
    while dir.starts_with(&mount) && dir != mount {
        if writable(&dir.join("cgroup.procs")) {
            best = Some(dir.clone());
        }
        dir = dir.parent()?.to_path_buf();
    }
    best
}

/// Path of an app's group, whether or not it exists yet.
pub fn app_cgroup_path(app_id: &str) -> Option<PathBuf> {
    Some(base()?.join(APPS_GROUP).join(app_id))
}

/// Path of an app's group from the top of the cgroup tree, as the kernel
/// counts its depth.
pub fn cgroup_depth(path: &Path) -> Option<usize> {
    Some(path.strip_prefix(mount_point()?).ok()?.components().count())
}

/// Creates the group and sets its limits. Returns `None` when this system or
/// session gives us no cgroup to work with.
pub fn create(app_id: &str, memory_mb: u64, cpu_pct: u8) -> Option<AppCgroup> {
    let path = app_cgroup_path(app_id)?;
    fs::create_dir_all(&path).ok()?;
    let mut problems = Vec::new();
    for dir in [path.parent()?.parent()?, path.parent()?] {
        for controller in ["+cpu", "+memory"] {
            // Each one may be missing or already on. The limits below tell.
            let _ = fs::write(dir.join("cgroup.subtree_control"), controller);
        }
    }
    let quota = u64::from(cpu_pct) * CPU_PERIOD_US / 100;
    let limits = [
        ("cpu.max", format!("{} {}", quota, CPU_PERIOD_US), "CPU"),
        (
            "memory.max",
            (memory_mb * 1024 * 1024).to_string(),
            "total memory",
        ),
    ];
    for (file, value, label) in limits {
        if let Err(e) = fs::write(path.join(file), value) {
            problems.push(format!("{} limit not applied: {}", label, e));
        }
    }
    Some(AppCgroup { path, problems })
}
