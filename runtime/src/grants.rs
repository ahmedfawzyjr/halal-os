//! Turns an app manifest and its granted capabilities into a sandbox.
//!
//! Anything not listed here is absent from the sandbox: there is no device
//! node, socket or directory for it. A capability adds exactly the resources
//! below. If one cannot be given without also giving something that was not
//! granted, the launch is refused.

use crate::sandbox::{self, Access, Bind, Identity, Limits, Spec};
use crate::{cgroup, validate_manifest, x11, AppRuntimeManifest, RuntimePolicy};
use serde_json::json;
use std::collections::BTreeSet;
use std::env;
use std::ffi::{CStr, CString};
use std::fs;
use std::io::Read;
use std::os::fd::{AsRawFd, OwnedFd};
use std::os::unix::fs::{DirBuilderExt, FileTypeExt, MetadataExt};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Output, Stdio};

pub const NOBODY: Identity = Identity {
    uid: 65534,
    gid: 65534,
    groups: Vec::new(),
};

/// Capabilities that open something in the sandbox. Others, such as
/// `ipc:publish:x`, are for the IPC broker.
pub const RESOURCE_CAPABILITIES: &[&str] = &[
    "network",
    "camera",
    "microphone",
    "audio",
    "gpu",
    "display",
    "clipboard",
    "location",
    "notifications",
    "local_storage",
];

/// Host directories that no manifest may ask for, because they hold sockets,
/// devices or kernel interfaces that would undo the isolation.
const NEVER_SHARED: &[&str] = &["/proc", "/sys", "/dev", "/run"];
/// Directories that are too broad to share whole.
const NEVER_WHOLE: &[&str] = &[
    "/", "/tmp", "/home", "/root", "/var", "/etc", "/mnt", "/media",
];

#[derive(Debug, Clone, Default)]
pub struct LaunchOptions {
    /// Run as this user. Only root can choose one.
    pub run_as: Option<u32>,
    /// Put the app in its cgroup, and fail if that is not possible.
    pub require_cgroup: bool,
}

/// A sandbox that is ready to start, with the helpers it needs.
pub struct Launch {
    pub spec: Spec,
    warnings: Vec<String>,
    granted: BTreeSet<String>,
    app_id: String,
    // Stopped when dropped, after the app has ended.
    _dbus: Vec<BusProxy>,
    _x11: Option<x11::Proxy>,
    _dir: Option<PrivateDir>,
}

impl Launch {
    pub fn warnings(&self) -> &[String] {
        &self.warnings
    }

    pub fn status(&self) -> Result<ExitStatus, String> {
        sandbox::status(&self.spec)
    }

    /// The sandbox keeps running only as long as `self` exists.
    pub fn spawn(&self) -> Result<Child, String> {
        sandbox::spawn(&self.spec)
    }

    pub fn output(&self) -> Result<Output, String> {
        sandbox::output(&self.spec)
    }

    pub fn describe(&self) -> serde_json::Value {
        let binds: Vec<_> = self
            .spec
            .binds
            .iter()
            .map(|b| {
                json!({
                    "source": b.source,
                    "target": b.target,
                    "access": match b.access {
                        Access::ReadOnly => "read-only",
                        Access::ReadWrite => "read-write",
                        Access::Device => "device",
                    }
                })
            })
            .collect();
        json!({
            "app_id": self.app_id,
            "program": self.spec.program,
            "granted": self.granted,
            "network": self.spec.network,
            "binds": binds,
            "environment": self.spec.env.iter().map(|(k, _)| k).collect::<Vec<_>>(),
            "warnings": self.warnings,
        })
    }
}

fn read_only(path: &str) -> Bind {
    Bind {
        source: path.into(),
        target: path.into(),
        access: Access::ReadOnly,
    }
}

/// The part that every app gets: programs, libraries and harmless devices.
pub fn base_spec(program: PathBuf) -> Spec {
    let mut binds = vec![read_only("/usr")];
    let mut symlinks = vec![
        ("/dev/fd", "/proc/self/fd"),
        ("/dev/stdin", "/proc/self/fd/0"),
        ("/dev/stdout", "/proc/self/fd/1"),
        ("/dev/stderr", "/proc/self/fd/2"),
        ("/dev/ptmx", "pts/ptmx"),
    ]
    .into_iter()
    .map(|(a, b)| (PathBuf::from(a), PathBuf::from(b)))
    .collect::<Vec<_>>();
    for dir in ["/bin", "/sbin", "/lib", "/lib32", "/lib64", "/libx32"] {
        match fs::read_link(dir) {
            Ok(target) => symlinks.push((dir.into(), target)),
            Err(_) if Path::new(dir).is_dir() => binds.push(read_only(dir)),
            Err(_) => {}
        }
    }
    for file in [
        "/etc/ld.so.cache",
        "/etc/ld.so.conf",
        "/etc/ld.so.conf.d",
        "/etc/alternatives",
        "/etc/localtime",
        "/etc/fonts",
        "/etc/ssl/certs",
        "/etc/ca-certificates",
    ] {
        if Path::new(file).exists() {
            binds.push(read_only(file));
        }
    }
    for dev in ["null", "zero", "full", "random", "urandom", "tty"] {
        let path = PathBuf::from("/dev").join(dev);
        if path.exists() {
            binds.push(Bind {
                source: path.clone(),
                target: path,
                access: Access::Device,
            });
        }
    }
    Spec {
        program,
        args: Vec::new(),
        env: vec![("PATH".into(), "/usr/local/bin:/usr/bin:/bin".into())],
        cwd: "/".into(),
        binds,
        files: vec![(
            "/etc/nsswitch.conf".into(),
            b"passwd: files\ngroup: files\nhosts: files dns\n".to_vec(),
        )],
        symlinks,
        tmpfs: Vec::new(),
        network: false,
        limits: Limits {
            data_mb: 512,
            open_files: 256,
            processes: 1024,
        },
        identity: None,
        cgroup_procs: None,
    }
}

/// A directory only this user can enter, for helper sockets.
struct PrivateDir(PathBuf);

impl PrivateDir {
    fn new(owner: Option<&Identity>) -> Result<Self, String> {
        let mut random = [0u8; 8];
        fs::File::open("/dev/urandom")
            .and_then(|mut f| f.read_exact(&mut random))
            .map_err(|e| e.to_string())?;
        let name: String = random.iter().map(|b| format!("{:02x}", b)).collect();
        let path = env::temp_dir().join(format!("halal-launch-{}", name));
        // Creating fails if the name exists, so it cannot be prepared.
        fs::DirBuilder::new()
            .mode(0o700)
            .create(&path)
            .map_err(|e| format!("{}: {}", path.display(), e))?;
        let dir = Self(path);
        if let Some(id) = owner {
            std::os::unix::fs::chown(&dir.0, Some(id.uid), Some(id.gid))
                .map_err(|e| e.to_string())?;
        }
        Ok(dir)
    }
}

impl Drop for PrivateDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// `xdg-dbus-proxy` with a list of names the app may talk to. It ends when its
/// pipe is closed.
struct BusProxy {
    child: Child,
    _pipe: OwnedFd,
}

impl Drop for BusProxy {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl BusProxy {
    fn start(
        address: &str,
        socket: &Path,
        names: &[&str],
        identity: Option<&Identity>,
    ) -> Result<Self, String> {
        let (reader, writer) = std::io::pipe().map_err(|e| e.to_string())?;
        let fd = writer.as_raw_fd();
        let mut cmd = Command::new("xdg-dbus-proxy");
        cmd.arg(format!("--fd={}", fd))
            .arg(address)
            .arg(socket)
            .arg("--filter")
            .args(names.iter().map(|n| format!("--talk={}", n)))
            .stdin(Stdio::null());
        if let Some(id) = identity {
            cmd.uid(id.uid).gid(id.gid);
        }
        unsafe {
            cmd.pre_exec(move || {
                if libc::fcntl(fd, libc::F_SETFD, 0) < 0 {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
        let child = cmd
            .spawn()
            .map_err(|e| format!("xdg-dbus-proxy is needed for this permission: {}", e))?;
        drop(writer);
        let mut reader = reader;
        let proxy_ready = reader.read(&mut [0u8; 1]);
        let proxy = Self {
            child,
            _pipe: reader.into(),
        };
        match proxy_ready {
            Ok(1) => Ok(proxy),
            _ => Err("xdg-dbus-proxy did not start".into()),
        }
    }
}

struct Account {
    gid: u32,
    groups: Vec<u32>,
}

/// Primary and supplementary groups of a user, from the system's user list.
fn account(uid: u32) -> Result<Account, String> {
    let mut buf = vec![0 as libc::c_char; 16 * 1024];
    let mut pwd: libc::passwd = unsafe { std::mem::zeroed() };
    let mut found = std::ptr::null_mut();
    let r = unsafe { libc::getpwuid_r(uid, &mut pwd, buf.as_mut_ptr(), buf.len(), &mut found) };
    if r != 0 || found.is_null() {
        return Err(format!("There is no user with id {}", uid));
    }
    let name: CString = unsafe { CStr::from_ptr(pwd.pw_name) }.to_owned();
    let mut groups = vec![0 as libc::gid_t; 256];
    let mut count = groups.len() as libc::c_int;
    let n =
        unsafe { libc::getgrouplist(name.as_ptr(), pwd.pw_gid, groups.as_mut_ptr(), &mut count) };
    if n < 0 {
        return Err(format!("User {} is in too many groups", uid));
    }
    groups.truncate(count as usize);
    Ok(Account {
        gid: pwd.pw_gid,
        groups,
    })
}

/// The user that the app runs as. Root never runs apps itself: it uses the
/// user who called sudo, or `nobody`.
fn choose_identity(run_as: Option<u32>) -> Result<Option<Identity>, String> {
    let current = unsafe { libc::geteuid() };
    if current != 0 {
        return match run_as {
            Some(uid) if uid != current => Err("Only root can run an app as another user".into()),
            _ => Ok(None),
        };
    }
    let wanted = run_as.or_else(|| env::var("SUDO_UID").ok()?.parse().ok());
    match wanted {
        Some(0) => Err("Refusing to run an app as root".into()),
        Some(uid) => account(uid).map(|a| {
            Some(Identity {
                uid,
                gid: a.gid,
                groups: a.groups,
            })
        }),
        None => Ok(Some(NOBODY)),
    }
}

/// Finds the program the way a shell would, but only in system directories.
fn resolve_program(entrypoint: &str) -> Result<PathBuf, String> {
    let path = Path::new(entrypoint);
    if path.is_absolute() {
        return path
            .canonicalize()
            .map_err(|e| format!("Program '{}': {}", entrypoint, e));
    }
    if entrypoint.contains('/') {
        return Err("entrypoint must be a program name or an absolute path".into());
    }
    ["/usr/local/bin", "/usr/bin", "/bin", "/usr/sbin", "/sbin"]
        .iter()
        .map(|d| Path::new(d).join(entrypoint))
        .find(|p| p.is_file())
        .ok_or_else(|| format!("Program '{}' was not found", entrypoint))
}

/// Checks a path from a manifest after resolving links, so that a link cannot
/// stand in for a forbidden directory.
fn check_shared_path(path: &str, writable: bool) -> Result<PathBuf, String> {
    let real = Path::new(path)
        .canonicalize()
        .map_err(|e| format!("{}: {}", path, e))?;
    let system = [
        "/etc", "/usr", "/boot", "/bin", "/sbin", "/lib", "/lib64", "/var/lib",
    ];
    let forbidden = NEVER_WHOLE.iter().any(|p| real == Path::new(p))
        || NEVER_SHARED.iter().any(|p| real.starts_with(p))
        || (writable && system.iter().any(|p| real.starts_with(p)));
    if forbidden {
        return Err(format!(
            "'{}' ({}) cannot be shared with an app",
            path,
            real.display()
        ));
    }
    Ok(real)
}

/// Creates a missing directory for the app, owned by the app's user.
fn ensure_dir(path: &Path, owner: Option<&Identity>) -> Result<(), String> {
    match fs::DirBuilder::new().mode(0o700).create(path) {
        Ok(()) => {
            if let Some(id) = owner {
                std::os::unix::fs::lchown(path, Some(id.uid), Some(id.gid))
                    .map_err(|e| e.to_string())?;
            }
            Ok(())
        }
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            let meta = fs::symlink_metadata(path).map_err(|e| e.to_string())?;
            let uid = owner.map_or_else(|| unsafe { libc::geteuid() }, |i| i.uid);
            // Someone else's directory or a link could redirect the app's data.
            if meta.uid() != uid && meta.uid() != 0 {
                return Err(format!("{} belongs to another user", path.display()));
            }
            if meta.file_type().is_symlink() {
                return Err(format!("{} is a link", path.display()));
            }
            Ok(())
        }
        Err(e) => Err(format!("{}: {}", path.display(), e)),
    }
}

/// Persistent private storage of one app.
fn data_dir(app_id: &str, identity: Option<&Identity>) -> Result<PathBuf, String> {
    let base = match env::var_os("HALAL_APP_DATA_DIR") {
        Some(d) => PathBuf::from(d),
        None if identity.is_some() => PathBuf::from("/var/lib/halal-apps"),
        None => env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
            .ok_or("HOME is not set")?
            .join("halal-apps"),
    };
    fs::create_dir_all(&base).map_err(|e| format!("{}: {}", base.display(), e))?;
    let base = match identity {
        // Two users must not share the same app's data.
        Some(id) => {
            let per_user = base.join(id.uid.to_string());
            ensure_dir(&per_user, Some(id))?;
            per_user
        }
        None => base,
    };
    let dir = base.join(app_id);
    ensure_dir(&dir, identity)?;
    Ok(dir)
}

fn device_nodes(dir: &str, wanted: impl Fn(&str) -> bool) -> Vec<Bind> {
    let mut out = Vec::new();
    for e in fs::read_dir(dir).into_iter().flatten().flatten() {
        let is_device = e.file_type().is_ok_and(|t| t.is_char_device());
        if is_device && wanted(&e.file_name().to_string_lossy()) {
            out.push(Bind {
                source: e.path(),
                target: e.path(),
                access: Access::Device,
            });
        }
    }
    out.sort_by(|a, b| a.target.cmp(&b.target));
    out
}

fn has_digits_after(name: &str, prefix: &str) -> bool {
    name.strip_prefix(prefix)
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// Device nodes for the granted capabilities. This is the whole list: a
/// device that no rule names does not exist in the sandbox.
pub fn devices_for(granted: &BTreeSet<String>) -> Vec<Bind> {
    let has = |c: &str| granted.contains(c);
    let mut out = Vec::new();
    if has("camera") {
        out.extend(device_nodes("/dev", |n| {
            has_digits_after(n, "video")
                || has_digits_after(n, "media")
                || has_digits_after(n, "v4l-subdev")
        }));
    }
    if has("microphone") {
        out.extend(device_nodes("/dev/snd", |_| true));
    } else if has("audio") {
        // Names ending in `p` are for playback and in `c` for capture.
        out.extend(device_nodes("/dev/snd", |n| {
            n == "timer" || n.starts_with("controlC") || (n.starts_with("pcm") && n.ends_with('p'))
        }));
    }
    if has("gpu") {
        out.extend(device_nodes("/dev/dri", |n| {
            n.starts_with("renderD") || n.starts_with("card")
        }));
    }
    out
}

/// True if a program that shares our network could use the X server or a
/// message bus through a socket that has no path and so cannot be hidden.
fn abstract_desktop_sockets() -> bool {
    fs::read_to_string("/proc/net/unix")
        .is_ok_and(|t| t.contains(" @/tmp/.X11-unix/") || t.contains(" @/tmp/dbus-"))
}

struct Builder {
    spec: Spec,
    uid: u32,
    host_runtime: PathBuf,
    app_runtime: PathBuf,
    dir: Option<PrivateDir>,
    dbus: Vec<BusProxy>,
    x11: Option<x11::Proxy>,
}

impl Builder {
    fn helper_dir(&mut self) -> Result<PathBuf, String> {
        if self.dir.is_none() {
            self.dir = Some(PrivateDir::new(self.spec.identity.as_ref())?);
        }
        Ok(self.dir.as_ref().map(|d| d.0.clone()).unwrap_or_default())
    }

    fn set_env(&mut self, key: &str, value: impl Into<String>) {
        self.spec.env.retain(|(k, _)| k != key);
        self.spec.env.push((key.into(), value.into()));
    }

    /// Shows a socket of the user's session to the app.
    fn share_socket(&mut self, source: PathBuf, target: PathBuf) {
        self.spec.binds.push(Bind {
            source,
            target,
            access: Access::ReadOnly,
        });
    }

    fn bus(&mut self, system: bool, names: &[&str]) -> Result<(), String> {
        let (address, file, variable) = if system {
            (
                env::var("DBUS_SYSTEM_BUS_ADDRESS")
                    .unwrap_or_else(|_| "unix:path=/run/dbus/system_bus_socket".into()),
                "system-bus",
                "DBUS_SYSTEM_BUS_ADDRESS",
            )
        } else {
            (
                env::var("DBUS_SESSION_BUS_ADDRESS").unwrap_or_else(|_| {
                    format!("unix:path={}", self.host_runtime.join("bus").display())
                }),
                "session-bus",
                "DBUS_SESSION_BUS_ADDRESS",
            )
        };
        let socket = self.helper_dir()?.join(file);
        self.dbus.push(BusProxy::start(
            &address,
            &socket,
            names,
            self.spec.identity.as_ref(),
        )?);
        let target = self.app_runtime.join(file);
        self.share_socket(socket, target.clone());
        self.set_env(variable, format!("unix:path={}", target.display()));
        Ok(())
    }

    fn sound_and_camera(&mut self, granted: &BTreeSet<String>) {
        self.spec.binds.extend(devices_for(granted));
        // The PulseAudio socket can record as well as play, and the PipeWire
        // one also carries cameras, so they need the stronger permissions.
        if granted.contains("microphone") {
            let pulse = self.host_runtime.join("pulse/native");
            if pulse.exists() {
                let target = self.app_runtime.join("pulse/native");
                self.set_env("PULSE_SERVER", format!("unix:{}", target.display()));
                self.share_socket(pulse, target);
            }
            let pipewire = self.host_runtime.join("pipewire-0");
            if granted.contains("camera") && pipewire.exists() {
                let target = self.app_runtime.join("pipewire-0");
                self.share_socket(pipewire, target);
            }
        }
    }

    fn display(&mut self, clipboard: bool) -> Result<(), String> {
        let wayland = env::var("WAYLAND_DISPLAY")
            .ok()
            .filter(|n| !n.contains('/') && !n.is_empty())
            .map(|n| (self.host_runtime.join(&n), n))
            .filter(|(p, _)| p.exists());
        let x = env::var("DISPLAY")
            .ok()
            .and_then(|d| x11::Display::parse(&d));
        if clipboard {
            if let Some((socket, name)) = &wayland {
                let target = self.app_runtime.join(name);
                self.share_socket(socket.clone(), target);
                self.set_env("WAYLAND_DISPLAY", name.clone());
            }
        }
        match (x, wayland) {
            (Some(x), _) => {
                let dir = self.helper_dir()?;
                // Without the clipboard permission the X server is told that
                // the app is untrusted. It then keeps other windows' selection,
                // content and key presses from it.
                let proxy = x11::Proxy::start(&x, &dir, !clipboard, self.uid)?;
                self.share_socket(proxy.socket().into(), x.socket_path());
                self.set_env("DISPLAY", x.name());
                self.x11 = Some(proxy);
                Ok(())
            }
            (None, Some(_)) if clipboard => Ok(()),
            (None, Some(_)) => Err(
                "This Wayland session has no X server, and Wayland cannot hide the clipboard \
                 from an app. Grant 'clipboard' too, or do not grant 'display'."
                    .into(),
            ),
            (None, None) => Err("'display' is granted but there is no display".into()),
        }
    }
}

/// Validates the manifest and builds the sandbox for its capabilities.
pub fn prepare(
    manifest: &AppRuntimeManifest,
    policy: &RuntimePolicy,
    options: &LaunchOptions,
) -> Result<Launch, String> {
    validate_manifest(manifest, policy).map_err(|errs| errs.join("; "))?;
    let granted: BTreeSet<String> = manifest
        .capabilities
        .iter()
        .map(|c| c.to_ascii_lowercase())
        .filter(|c| RESOURCE_CAPABILITIES.contains(&c.as_str()))
        .collect();
    let has = |c: &str| granted.contains(c);
    let network = has("network") && manifest.resource_limits.network_mode != "none";

    let identity = choose_identity(options.run_as)?;
    let uid = identity
        .as_ref()
        .map_or_else(|| unsafe { libc::geteuid() }, |i| i.uid);
    let program = resolve_program(&manifest.entrypoint)?;
    let mut warnings = Vec::new();

    let mut spec = base_spec(program.clone());
    spec.args = manifest.args.clone();
    spec.limits.data_mb = manifest.resource_limits.max_memory_mb;
    spec.limits.open_files = manifest.resource_limits.max_open_files.into();
    spec.identity = identity;
    spec.network = network;

    for path in &manifest.read_only_paths {
        let real = check_shared_path(path, false)?;
        // Already part of every sandbox.
        if real.starts_with("/usr") {
            continue;
        }
        spec.binds.push(Bind {
            source: real,
            target: path.into(),
            access: Access::ReadOnly,
        });
    }
    for path in &manifest.writable_paths {
        ensure_dir(Path::new(path), spec.identity.as_ref())?;
        spec.binds.push(Bind {
            source: check_shared_path(path, true)?,
            target: path.into(),
            access: Access::ReadWrite,
        });
    }
    let visible =
        program.starts_with("/usr") || spec.binds.iter().any(|b| program.starts_with(&b.target));
    if !visible {
        spec.binds.push(Bind {
            source: program.clone(),
            target: program,
            access: Access::ReadOnly,
        });
    }

    let app_runtime = PathBuf::from(format!("/run/user/{}", uid));
    spec.tmpfs.push(app_runtime.clone());
    let home = PathBuf::from("/home/app");
    if has("local_storage") {
        spec.binds.push(Bind {
            source: data_dir(&manifest.app_id, spec.identity.as_ref())?,
            target: home.clone(),
            access: Access::ReadWrite,
        });
    } else {
        spec.tmpfs.push(home.clone());
    }
    spec.cwd = home.clone();
    let gid = spec
        .identity
        .as_ref()
        .map_or_else(|| unsafe { libc::getegid() }, |i| i.gid);
    spec.files.push((
        "/etc/passwd".into(),
        format!("app:x:{}:{}:app:/home/app:/bin/sh\n", uid, gid).into_bytes(),
    ));
    spec.files.push((
        "/etc/group".into(),
        format!("app:x:{}:\n", gid).into_bytes(),
    ));

    if network {
        for file in ["/etc/resolv.conf", "/etc/hosts", "/etc/services"] {
            if Path::new(file).exists() {
                spec.binds.push(read_only(file));
            }
        }
        if !(has("display") && has("clipboard"))
            && !sandbox::abstract_sockets_can_be_blocked()
            && abstract_desktop_sockets()
        {
            return Err(
                "An app with network access could reach the display server through its abstract \
                 socket, and this kernel cannot prevent that (Linux 6.12 can). Start the X \
                 server with '-nolisten local'."
                    .into(),
            );
        }
    }

    let host_runtime = env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(format!("/run/user/{}", uid)));
    let mut b = Builder {
        spec,
        uid,
        host_runtime,
        app_runtime: app_runtime.clone(),
        dir: None,
        dbus: Vec::new(),
        x11: None,
    };
    b.sound_and_camera(&granted);
    if has("gpu") && Path::new("/sys/dev/char").exists() {
        // Graphics libraries look up the card's driver here.
        for p in ["/sys/dev/char", "/sys/devices"] {
            b.spec.binds.push(read_only(p));
        }
    }
    if has("display") {
        b.display(has("clipboard"))?;
    } else if has("clipboard") {
        return Err("'clipboard' has no effect without 'display'".into());
    }
    if has("location") {
        b.bus(true, &["org.freedesktop.GeoClue2"])?;
    }
    if has("notifications") {
        b.bus(false, &["org.freedesktop.Notifications"])?;
    }

    for key in &manifest.env_allowlist {
        // These name sockets and are set above for what was granted.
        let reserved = [
            "PATH",
            "HOME",
            "DISPLAY",
            "WAYLAND_DISPLAY",
            "XAUTHORITY",
            "XDG_RUNTIME_DIR",
            "DBUS_SESSION_BUS_ADDRESS",
            "DBUS_SYSTEM_BUS_ADDRESS",
            "PULSE_SERVER",
        ];
        if reserved.contains(&key.as_str()) {
            continue;
        }
        if let Ok(val) = env::var(key) {
            b.set_env(key, val);
        }
    }
    b.set_env("HOME", home.to_string_lossy());
    b.set_env("XDG_RUNTIME_DIR", app_runtime.to_string_lossy());
    b.set_env("HALAL_RUNTIME", "2.0.0");
    b.set_env("HALAL_APP_ID", manifest.app_id.clone());
    b.set_env("HALAL_CAPS", manifest.capabilities.join(","));

    let limits = &manifest.resource_limits;
    match cgroup::create(&manifest.app_id, limits.max_memory_mb, limits.max_cpu_pct) {
        Some(group) => {
            warnings.extend(group.problems);
            b.spec.cgroup_procs = Some(group.path.join("cgroup.procs"));
        }
        None if options.require_cgroup => {
            return Err("The app needs its own cgroup, and none can be created".into());
        }
        None => warnings.push(
            "No cgroup is available: the CPU limit is not applied and the memory limit is per process"
                .into(),
        ),
    }

    Ok(Launch {
        spec: b.spec,
        warnings,
        granted,
        app_id: manifest.app_id.clone(),
        _dbus: b.dbus,
        _x11: b.x11,
        _dir: b.dir,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_paths_are_checked_after_resolving_links() {
        let dir = PrivateDir::new(None).unwrap();
        let link = dir.0.join("innocent");
        std::os::unix::fs::symlink("/etc", &link).unwrap();
        assert!(check_shared_path(link.to_str().unwrap(), true).is_err());
        for bad in ["/", "/proc/1", "/dev", "/tmp"] {
            assert!(check_shared_path(bad, false).is_err(), "{}", bad);
        }
        assert!(check_shared_path(dir.0.to_str().unwrap(), true).is_ok());
    }
}
