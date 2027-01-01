//! Starts apps with exactly the permissions that the user granted.
//!
//! The manifest says what an app would like. The permission database says what
//! it gets. Everything else is absent from the sandbox. A permission that
//! expires or is revoked while the app runs ends the app, because an open
//! camera or socket cannot be taken away from a running process.

use crate::firewall::{self, Mode, Policies};
use crate::{now_unix, PermissionStore};
use halal_runtime::grants::{prepare, LaunchOptions, RESOURCE_CAPABILITIES};
use halal_runtime::{load_manifest, sandbox, AppRuntimeManifest, RuntimePolicy};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

const CHECK_INTERVAL: Duration = Duration::from_millis(250);
/// Exit code when a permission ended while the app was running.
pub const EXIT_PERMISSION_ENDED: i32 = 126;

pub struct LaunchRequest {
    pub manifest: PathBuf,
    pub permissions: PathBuf,
    pub firewall: PathBuf,
    pub log: PathBuf,
    pub run_as: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogEntry {
    pub time_unix: u64,
    pub app: String,
    pub event: String,
    pub allowed: Vec<String>,
    pub denied: Vec<String>,
}

fn write_log(path: &Path, entry: &LogEntry) -> Result<(), String> {
    let mut line = serde_json::to_vec(entry).map_err(|e| e.to_string())?;
    line.push(b'\n');
    fs::OpenOptions::new()
        .create(true)
        .append(true)
        .mode(0o600)
        .open(path)
        .and_then(|mut f| f.write_all(&line))
        .map_err(|e| format!("{}: {}", path.display(), e))
}

/// Splits the capabilities that open something into granted and denied ones.
fn split_capabilities(
    manifest: &AppRuntimeManifest,
    store: &PermissionStore,
    now: u64,
) -> (Vec<String>, Vec<String>) {
    manifest
        .capabilities
        .iter()
        .map(|c| c.to_ascii_lowercase())
        .filter(|c| RESOURCE_CAPABILITIES.contains(&c.as_str()))
        .partition(|c| store.is_allowed(&manifest.app_id, c, now))
}

/// An app that could write to these files could grant itself anything.
fn check_control_files(
    manifest: &AppRuntimeManifest,
    request: &LaunchRequest,
) -> Result<(), String> {
    let resolve = |p: &Path| -> Option<PathBuf> {
        p.canonicalize().ok().or_else(|| {
            let dir = p.parent().filter(|d| !d.as_os_str().is_empty());
            Some(
                dir.unwrap_or(Path::new("."))
                    .canonicalize()
                    .ok()?
                    .join(p.file_name()?),
            )
        })
    };
    for w in &manifest.writable_paths {
        let Ok(dir) = Path::new(w).canonicalize() else {
            continue;
        };
        for f in [
            &request.manifest,
            &request.permissions,
            &request.firewall,
            &request.log,
        ] {
            if resolve(f).is_some_and(|f| f.starts_with(&dir)) {
                return Err(format!(
                    "'{}' would let the app change its own permissions",
                    w
                ));
            }
        }
    }
    Ok(())
}

pub struct Decision {
    pub manifest: AppRuntimeManifest,
    pub allowed: Vec<String>,
    pub denied: Vec<String>,
    needs_rules: bool,
}

/// Applies the permission database and the firewall policy to a manifest.
pub fn decide(request: &LaunchRequest) -> Result<Decision, String> {
    let mut manifest = load_manifest(&request.manifest)?;
    check_control_files(&manifest, request)?;
    let store = PermissionStore::load_strict(&request.permissions)?;
    let (mut allowed, mut denied) = split_capabilities(&manifest, &store, now_unix());
    let policies = Policies::load(&request.firewall)?;
    let policy = policies.apps.get(&manifest.app_id);
    if policy.is_some_and(|p| p.mode == Mode::Deny) && allowed.iter().any(|c| c == "network") {
        allowed.retain(|c| c != "network");
        denied.push("network".into());
    }
    let network = allowed.iter().any(|c| c == "network");
    manifest.capabilities.retain(|c| {
        let c = c.to_ascii_lowercase();
        !RESOURCE_CAPABILITIES.contains(&c.as_str()) || allowed.contains(&c)
    });
    if !network {
        manifest.resource_limits.network_mode = "none".into();
    }
    Ok(Decision {
        needs_rules: network && policy.is_some(),
        manifest,
        allowed,
        denied,
    })
}

pub fn run(request: &LaunchRequest) -> Result<i32, String> {
    let decision = decide(request)?;
    if decision.needs_rules {
        if unsafe { libc::geteuid() } != 0 {
            return Err(
                "This app has firewall rules. They can only be enforced when it is started \
                 through root (sudo halal-security --launch)."
                    .into(),
            );
        }
        firewall::apply(&Policies::load(&request.firewall)?)?;
    }
    let options = LaunchOptions {
        run_as: request.run_as,
        require_cgroup: decision.needs_rules,
    };
    let launch = prepare(&decision.manifest, &RuntimePolicy::default(), &options)?;
    for w in launch.warnings() {
        eprintln!("Warning: {}", w);
    }
    let app = &decision.manifest.app_id;
    for d in &decision.denied {
        eprintln!("[halalguard] {}: '{}' is not granted", app, d);
    }
    let entry = |event: &str| LogEntry {
        time_unix: now_unix(),
        app: app.clone(),
        event: event.into(),
        allowed: decision.allowed.clone(),
        denied: decision.denied.clone(),
    };
    write_log(&request.log, &entry("launch"))?;
    let mut child = launch.spawn()?;
    loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            return Ok(sandbox::exit_code(status));
        }
        std::thread::sleep(CHECK_INTERVAL);
        // An unreadable database grants nothing.
        let store = PermissionStore::load(&request.permissions);
        let now = now_unix();
        let ended = decision
            .allowed
            .iter()
            .find(|c| !store.is_allowed(app, c, now));
        if let Some(c) = ended {
            child.kill().map_err(|e| e.to_string())?;
            child.wait().map_err(|e| e.to_string())?;
            write_log(&request.log, &entry("permission-ended"))?;
            eprintln!(
                "[halalguard] {} was ended: '{}' is no longer granted",
                app, c
            );
            return Ok(EXIT_PERMISSION_ENDED);
        }
    }
}

pub fn read_log(path: &Path) -> Result<Vec<LogEntry>, String> {
    let file = match fs::File::open(path) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("{}: {}", path.display(), e)),
    };
    BufReader::new(file)
        .lines()
        .map(|l| {
            let l = l.map_err(|e| e.to_string())?;
            serde_json::from_str(&l).map_err(|e| format!("{}: {}", path.display(), e))
        })
        .collect()
}

#[derive(Debug, Serialize)]
pub struct ReviewItem {
    pub app: String,
    pub permission: String,
    pub state: &'static str,
    pub expires_at_unix: Option<u64>,
    pub last_used_unix: Option<u64>,
    /// What we suggest, or `None` if the grant looks fine.
    pub advice: Option<&'static str>,
}

const UNUSED_SECONDS: u64 = 30 * 24 * 3600;

/// Lists every grant with its last use, and what to clean up.
pub fn review(store: &PermissionStore, log: &[LogEntry], now: u64) -> Vec<ReviewItem> {
    let mut used: BTreeMap<(&str, &str), u64> = BTreeMap::new();
    let mut started: BTreeMap<&str, u64> = BTreeMap::new();
    for e in log.iter().filter(|e| e.event == "launch") {
        started.entry(&e.app).or_insert(e.time_unix);
        for c in &e.allowed {
            used.insert((&e.app, c), e.time_unix);
        }
    }
    let mut out = Vec::new();
    for (app, perms) in &store.apps {
        for (permission, grant) in perms {
            let active = store.is_allowed(app, permission, now);
            let last = used.get(&(app.as_str(), permission.as_str())).copied();
            let old = last
                .or_else(|| started.get(app.as_str()).copied())
                .is_some_and(|t| now.saturating_sub(t) > UNUSED_SECONDS);
            out.push(ReviewItem {
                app: app.clone(),
                permission: permission.clone(),
                state: if active { "active" } else { "expired" },
                expires_at_unix: grant.expires_at_unix,
                last_used_unix: last,
                advice: match (active, last) {
                    (false, _) => Some("remove: it has expired"),
                    (true, _) if old => Some("revoke: not used for 30 days"),
                    _ => None,
                },
            });
        }
    }
    out
}

/// Flatpak options that match the granted permissions. Everything that is not
/// granted is taken away, also if the app's author asked for it.
pub fn flatpak_overrides(store: &PermissionStore, app: &str, now: u64) -> Vec<String> {
    let has = |p: &str| store.is_allowed(app, p, now);
    let option = |on: bool, yes: &str, no: &str, value: &str| {
        format!("--{}={}", if on { yes } else { no }, value)
    };
    let share = |on, v| option(on, "share", "unshare", v);
    let socket = |on, v| option(on, "socket", "nosocket", v);
    let device = |on, v| option(on, "device", "nodevice", v);
    let talk = |on, v| option(on, "talk-name", "no-talk-name", v);
    let system_talk = |on, v| option(on, "system-talk-name", "system-no-talk-name", v);
    // Flatpak cannot show a window without also sharing the clipboard.
    let window = has("display") && has("clipboard");
    vec![
        share(has("network"), "network"),
        socket(window, "x11"),
        socket(false, "fallback-x11"),
        socket(window, "wayland"),
        socket(has("microphone"), "pulseaudio"),
        socket(false, "session-bus"),
        socket(false, "system-bus"),
        device(has("gpu"), "dri"),
        // The only flatpak option for cameras, and it opens all of /dev.
        device(has("camera"), "all"),
        system_talk(has("location"), "org.freedesktop.GeoClue2"),
        talk(has("notifications"), "org.freedesktop.Notifications"),
    ]
}
