//! Runs a program in new namespaces with a root directory that contains only
//! what it was given.
//!
//! The order of work in the child is: join the cgroup, give up root, create
//! the namespaces, become PID 1 of a new PID namespace, build the root
//! directory, drop every capability, install the seccomp filter, and start the
//! program. Any failure on the way ends the child, so the program never starts
//! with less isolation than asked for.
//!
//! Everything that needs memory allocation happens before the fork.

use crate::seccomp;
use libc::{c_int, c_long, c_ulong, c_void};
use serde_json::json;
use std::ffi::{CStr, CString};
use std::io;
use std::os::fd::RawFd;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Component, Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Output, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};

/// What a mount point in the sandbox shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Access {
    ReadOnly,
    ReadWrite,
    /// A device node, which the other kinds refuse to open.
    Device,
}

#[derive(Debug, Clone)]
pub struct Bind {
    pub source: PathBuf,
    pub target: PathBuf,
    pub access: Access,
}

#[derive(Debug, Clone)]
pub struct Limits {
    pub data_mb: u64,
    pub open_files: u64,
    pub processes: u64,
}

/// User and groups that the program runs as.
#[derive(Debug, Clone)]
pub struct Identity {
    pub uid: u32,
    pub gid: u32,
    pub groups: Vec<u32>,
}

impl Identity {
    pub fn current() -> Self {
        unsafe {
            Self {
                uid: libc::geteuid(),
                gid: libc::getegid(),
                groups: Vec::new(),
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct Spec {
    /// Absolute path of the program inside the sandbox.
    pub program: PathBuf,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
    pub cwd: PathBuf,
    pub binds: Vec<Bind>,
    /// Small files created in the sandbox's own root.
    pub files: Vec<(PathBuf, Vec<u8>)>,
    pub symlinks: Vec<(PathBuf, PathBuf)>,
    /// Empty writable directories in memory.
    pub tmpfs: Vec<PathBuf>,
    pub network: bool,
    pub limits: Limits,
    /// `None` keeps the current user.
    pub identity: Option<Identity>,
    /// `cgroup.procs` file of the group to join.
    pub cgroup_procs: Option<PathBuf>,
}

enum Op {
    Dir(CString),
    File(CString, Vec<u8>),
    Symlink(CString, CString),
    Tmpfs(CString),
    Bind {
        source: CString,
        target: CString,
        is_dir: bool,
        access: Access,
    },
}

const STAGES: &[&str] = &[
    "starting",
    "joining the app's cgroup",
    "changing to the unprivileged user",
    "creating the namespaces",
    "mapping the user",
    "creating the PID namespace",
    "preparing the mount tree",
    "creating a directory",
    "creating a file",
    "creating a link",
    "mounting a memory filesystem",
    "mounting a path",
    "restricting a mounted path",
    "mounting /proc",
    "mounting /dev/pts",
    "switching to the new root",
    "setting resource limits",
    "dropping capabilities",
    "restricting abstract sockets",
    "installing the seccomp filter",
    "starting the program",
];

/// Index into `STAGES`, in memory shared with the child, so that a failure
/// can be explained. The child reports only an error number by itself.
struct StageCell(*mut AtomicU32);

impl StageCell {
    fn new() -> io::Result<Self> {
        let p = unsafe {
            libc::mmap(
                std::ptr::null_mut(),
                std::mem::size_of::<AtomicU32>(),
                libc::PROT_READ | libc::PROT_WRITE,
                libc::MAP_SHARED | libc::MAP_ANONYMOUS,
                -1,
                0,
            )
        };
        if p == libc::MAP_FAILED {
            return Err(io::Error::last_os_error());
        }
        Ok(Self(p.cast()))
    }

    fn name(&self) -> &'static str {
        let i = unsafe { &*self.0 }.load(Ordering::SeqCst) as usize;
        STAGES.get(i).copied().unwrap_or("unknown step")
    }
}

impl Drop for StageCell {
    fn drop(&mut self) {
        unsafe { libc::munmap(self.0.cast(), std::mem::size_of::<AtomicU32>()) };
    }
}

struct Plan {
    stage: *mut AtomicU32,
    ops: Vec<Op>,
    cwd: CString,
    network: bool,
    limits: Limits,
    identity: Option<Identity>,
    uid_map: Vec<u8>,
    gid_map: Vec<u8>,
    cgroup_procs: Option<CString>,
    filter: Vec<libc::sock_filter>,
}

// The pointer refers to a shared mapping that outlives the child's use of it.
unsafe impl Send for Plan {}
unsafe impl Sync for Plan {}

fn c(path: &Path) -> Result<CString, String> {
    CString::new(path.as_os_str().as_bytes())
        .map_err(|_| format!("Path contains a NUL byte: {}", path.display()))
}

/// `/a/b` below the temporary mount point of the new or the old root.
fn below(prefix: &str, path: &Path) -> Result<PathBuf, String> {
    let ok = path.is_absolute()
        && path
            .components()
            .all(|p| matches!(p, Component::RootDir | Component::Normal(_)));
    if !ok {
        return Err(format!("Sandbox path must be absolute: {}", path.display()));
    }
    Ok(Path::new(prefix).join(path.strip_prefix("/").unwrap_or(path)))
}

fn last_error() -> io::Error {
    io::Error::last_os_error()
}

fn check(r: c_int) -> io::Result<()> {
    if r < 0 {
        Err(last_error())
    } else {
        Ok(())
    }
}

fn check_long(r: c_long) -> io::Result<()> {
    if r < 0 {
        Err(last_error())
    } else {
        Ok(())
    }
}

fn mount(
    source: &CStr,
    target: &CStr,
    kind: Option<&CStr>,
    flags: c_ulong,
    data: Option<&CStr>,
) -> io::Result<()> {
    check(unsafe {
        libc::mount(
            source.as_ptr(),
            target.as_ptr(),
            kind.map_or(std::ptr::null(), |k| k.as_ptr()),
            flags,
            data.map_or(std::ptr::null(), |d| d.as_ptr().cast::<c_void>()),
        )
    })
}

fn write_file(path: &CStr, data: &[u8], flags: c_int, mode: libc::mode_t) -> io::Result<()> {
    unsafe {
        let fd = libc::open(
            path.as_ptr(),
            flags | libc::O_WRONLY | libc::O_CLOEXEC,
            mode as libc::c_uint,
        );
        check(fd)?;
        let mut left = data;
        while !left.is_empty() {
            let n = libc::write(fd, left.as_ptr().cast(), left.len());
            if n <= 0 {
                let e = last_error();
                libc::close(fd);
                return Err(e);
            }
            left = &left[n as usize..];
        }
        libc::close(fd);
    }
    Ok(())
}

/// Adds restrictions to a mount and everything mounted below it.
fn restrict_mount(target: &CStr, attrs: u64, recursive: bool) -> io::Result<()> {
    let attr = libc::mount_attr {
        attr_set: attrs,
        attr_clr: 0,
        propagation: 0,
        userns_fd: 0,
    };
    let flags = if recursive { libc::AT_RECURSIVE } else { 0 };
    check_long(unsafe {
        libc::syscall(
            libc::SYS_mount_setattr,
            libc::AT_FDCWD,
            target.as_ptr(),
            flags,
            &attr as *const libc::mount_attr,
            std::mem::size_of::<libc::mount_attr>(),
        )
    })
}

fn mkdir(path: &CStr) -> io::Result<()> {
    match check(unsafe { libc::mkdir(path.as_ptr(), 0o755) }) {
        Err(e) if e.raw_os_error() == Some(libc::EEXIST) => Ok(()),
        other => other,
    }
}

const TMPFS_FLAGS: c_ulong = libc::MS_NOSUID | libc::MS_NODEV;

impl Plan {
    fn at(&self, index: usize) {
        unsafe { &*self.stage }.store(index as u32, Ordering::SeqCst);
    }

    fn apply(&self, op: &Op) -> io::Result<()> {
        match op {
            Op::Dir(path) => {
                self.at(7);
                mkdir(path)
            }
            Op::File(path, data) => {
                self.at(8);
                write_file(path, data, libc::O_CREAT | libc::O_EXCL, 0o644)
            }
            Op::Symlink(target, path) => {
                self.at(9);
                check(unsafe { libc::symlink(target.as_ptr(), path.as_ptr()) })
            }
            Op::Tmpfs(path) => {
                self.at(10);
                mount(
                    c"tmpfs",
                    path,
                    Some(c"tmpfs"),
                    TMPFS_FLAGS,
                    Some(c"mode=0755"),
                )
            }
            Op::Bind {
                source,
                target,
                is_dir,
                access,
            } => {
                self.at(11);
                if *is_dir {
                    mkdir(target)?;
                } else {
                    let fd = unsafe {
                        libc::open(
                            target.as_ptr(),
                            libc::O_CREAT | libc::O_RDONLY | libc::O_CLOEXEC | libc::O_NONBLOCK,
                            0o644 as libc::c_uint,
                        )
                    };
                    if fd >= 0 {
                        unsafe { libc::close(fd) };
                    }
                }
                mount(source, target, None, libc::MS_BIND | libc::MS_REC, None)?;
                self.at(12);
                let attrs = libc::MOUNT_ATTR_NOSUID
                    | match access {
                        Access::ReadOnly => libc::MOUNT_ATTR_RDONLY | libc::MOUNT_ATTR_NODEV,
                        Access::ReadWrite => libc::MOUNT_ATTR_NODEV,
                        Access::Device => libc::MOUNT_ATTR_NOEXEC,
                    };
                restrict_mount(target, attrs, true)
            }
        }
    }

    fn give_up_root(&self) -> io::Result<()> {
        self.at(2);
        let Some(id) = &self.identity else {
            return Ok(());
        };
        unsafe {
            check(libc::setgroups(id.groups.len(), id.groups.as_ptr()))?;
            check(libc::setresgid(id.gid, id.gid, id.gid))?;
            check(libc::setresuid(id.uid, id.uid, id.uid))?;
            // Changing user makes /proc/self belong to root, and the user map
            // has to be written there.
            check(libc::prctl(libc::PR_SET_DUMPABLE, 1, 0, 0, 0))
        }
    }

    fn create_namespaces(&self) -> io::Result<()> {
        self.at(3);
        let mut flags = libc::CLONE_NEWUSER
            | libc::CLONE_NEWNS
            | libc::CLONE_NEWPID
            | libc::CLONE_NEWIPC
            | libc::CLONE_NEWUTS
            | libc::CLONE_NEWCGROUP;
        if !self.network {
            flags |= libc::CLONE_NEWNET;
        }
        check(unsafe { libc::unshare(flags) })?;
        self.at(4);
        write_file(c"/proc/self/setgroups", b"deny", 0, 0)?;
        write_file(c"/proc/self/uid_map", &self.uid_map, 0, 0)?;
        write_file(c"/proc/self/gid_map", &self.gid_map, 0, 0)
    }

    fn build_root(&self) -> io::Result<()> {
        self.at(6);
        unsafe {
            check(libc::sethostname(c"halal-sandbox".as_ptr(), 13))?;
        }
        mount(c"none", c"/", None, libc::MS_SLAVE | libc::MS_REC, None)?;
        // A memory filesystem becomes the root first, so that every host path,
        // also below /tmp, can still be reached below /oldroot.
        mount(c"tmpfs", c"/tmp", Some(c"tmpfs"), TMPFS_FLAGS, None)?;
        mkdir(c"/tmp/newroot")?;
        mkdir(c"/tmp/oldroot")?;
        check_long(unsafe {
            libc::syscall(
                libc::SYS_pivot_root,
                c"/tmp".as_ptr(),
                c"/tmp/oldroot".as_ptr(),
            )
        })?;
        check(unsafe { libc::chdir(c"/".as_ptr()) })?;
        mount(
            c"tmpfs",
            c"/newroot",
            Some(c"tmpfs"),
            TMPFS_FLAGS,
            Some(c"mode=0755"),
        )?;
        for op in &self.ops {
            self.apply(op)?;
        }
        self.at(13);
        mount(
            c"proc",
            c"/newroot/proc",
            Some(c"proc"),
            TMPFS_FLAGS | libc::MS_NOEXEC,
            None,
        )?;
        self.at(14);
        mount(
            c"devpts",
            c"/newroot/dev/pts",
            Some(c"devpts"),
            libc::MS_NOSUID | libc::MS_NOEXEC,
            Some(c"newinstance,ptmxmode=0666,mode=620"),
        )?;
        self.at(15);
        unsafe {
            check(libc::umount2(c"/oldroot".as_ptr(), libc::MNT_DETACH))?;
            check(libc::chdir(c"/newroot".as_ptr()))?;
            check_long(libc::syscall(
                libc::SYS_pivot_root,
                c".".as_ptr(),
                c".".as_ptr(),
            ))?;
            check(libc::umount2(c".".as_ptr(), libc::MNT_DETACH))?;
            check(libc::chdir(c"/".as_ptr()))?;
        }
        restrict_mount(c"/", libc::MOUNT_ATTR_RDONLY, false)
    }

    fn set_limits(&self) -> io::Result<()> {
        self.at(16);
        let set = |which, value: u64| {
            let limit = libc::rlimit {
                rlim_cur: value as libc::rlim_t,
                rlim_max: value as libc::rlim_t,
            };
            check(unsafe { libc::setrlimit(which, &limit) })
        };
        // RLIMIT_DATA counts memory that a process can write to. RLIMIT_AS
        // would also count reserved addresses, which browsers use by the TB.
        set(libc::RLIMIT_DATA, self.limits.data_mb * 1024 * 1024)?;
        set(libc::RLIMIT_NOFILE, self.limits.open_files)?;
        set(libc::RLIMIT_NPROC, self.limits.processes)?;
        set(libc::RLIMIT_CORE, 0)
    }

    fn lock_down(&self) -> io::Result<()> {
        self.set_limits()?;
        self.at(17);
        unsafe {
            check(libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0))?;
            for cap in 0..64 {
                if libc::prctl(libc::PR_CAPBSET_READ, cap, 0, 0, 0) == 1 {
                    check(libc::prctl(libc::PR_CAPBSET_DROP, cap, 0, 0, 0))?;
                }
            }
            let header: [u32; 2] = [0x2008_0522, 0];
            let none = [0u32; 6];
            check_long(libc::syscall(
                libc::SYS_capset,
                header.as_ptr(),
                none.as_ptr(),
            ))?;
        }
        self.at(18);
        if self.network && abstract_sockets_can_be_blocked() {
            block_abstract_sockets()?;
        }
        self.at(19);
        let program = libc::sock_fprog {
            len: self.filter.len() as u16,
            filter: self.filter.as_ptr().cast_mut(),
        };
        check(unsafe {
            libc::prctl(
                libc::PR_SET_SECCOMP,
                libc::SECCOMP_MODE_FILTER as c_ulong,
                &program as *const libc::sock_fprog,
                0,
                0,
            )
        })
    }

    /// Runs in the forked child. Returning `Ok` lets the program start.
    fn enter(&self) -> io::Result<()> {
        unsafe {
            if let Some(path) = &self.cgroup_procs {
                self.at(1);
                write_file(path, b"0", 0, 0)?;
            }
            self.give_up_root()?;
            self.create_namespaces()?;
            self.at(5);
            check(libc::prctl(
                libc::PR_SET_PDEATHSIG,
                libc::SIGKILL as c_ulong,
                0,
                0,
                0,
            ))?;
            match libc::fork() {
                -1 => return Err(last_error()),
                0 => {}
                child => wait_and_exit(child),
            }
            // From here on this is PID 1 of the sandbox. Everything in the
            // sandbox ends when it does.
            check(libc::prctl(
                libc::PR_SET_PDEATHSIG,
                libc::SIGKILL as c_ulong,
                0,
                0,
                0,
            ))?;
            self.build_root()?;
            self.lock_down()?;
            self.at(20);
            match libc::fork() {
                -1 => return Err(last_error()),
                0 => {}
                child => wait_and_exit(child),
            }
            check(libc::chdir(self.cwd.as_ptr()))?;
            // Files that whoever started us left open must not get through.
            check_long(libc::syscall(
                libc::SYS_close_range,
                3 as libc::c_uint,
                libc::c_uint::MAX,
                libc::CLOSE_RANGE_CLOEXEC,
            ))
        }
    }
}

/// Collects children until `main` ends, then ends with the same status.
unsafe fn wait_and_exit(main: libc::pid_t) -> ! {
    // Holding on to these would keep the caller waiting for the end of a pipe.
    libc::syscall(
        libc::SYS_close_range,
        3 as libc::c_uint,
        libc::c_uint::MAX,
        0 as libc::c_uint,
    );
    loop {
        let mut status: c_int = 0;
        let pid = libc::wait4(-1, &mut status, 0, std::ptr::null_mut());
        if pid == main {
            let code = if libc::WIFSIGNALED(status) {
                128 + libc::WTERMSIG(status)
            } else {
                libc::WEXITSTATUS(status)
            };
            libc::_exit(code);
        }
        if pid < 0 && *libc::__errno_location() != libc::EINTR {
            libc::_exit(125);
        }
    }
}

// Landlock: only its scope for abstract Unix sockets is used. Files are
// already limited by the mount namespace.
const LANDLOCK_SCOPE_ABSTRACT_UNIX_SOCKET: u64 = 1;
const LANDLOCK_CREATE_RULESET_VERSION: u32 = 1;

/// True from Linux 6.12 on. Without it, an app that shares the network can
/// also reach abstract Unix sockets, such as the one of an X server.
pub fn abstract_sockets_can_be_blocked() -> bool {
    let abi = unsafe {
        libc::syscall(
            libc::SYS_landlock_create_ruleset,
            std::ptr::null::<c_void>(),
            0usize,
            LANDLOCK_CREATE_RULESET_VERSION,
        )
    };
    abi >= 6
}

fn block_abstract_sockets() -> io::Result<()> {
    // handled_access_fs, handled_access_net, scoped
    let attr: [u64; 3] = [0, 0, LANDLOCK_SCOPE_ABSTRACT_UNIX_SOCKET];
    unsafe {
        let fd = libc::syscall(
            libc::SYS_landlock_create_ruleset,
            attr.as_ptr(),
            std::mem::size_of_val(&attr),
            0u32,
        );
        check_long(fd)?;
        let r = check_long(libc::syscall(libc::SYS_landlock_restrict_self, fd, 0u32));
        libc::close(fd as RawFd);
        r
    }
}

/// Directories to create so that `path` can exist, outermost first.
fn push_parents(ops: &mut Vec<Op>, path: &Path) -> Result<(), String> {
    let mut parents: Vec<&Path> = path
        .ancestors()
        .skip(1)
        .take_while(|p| *p != Path::new("/newroot") && *p != Path::new("/"))
        .collect();
    parents.reverse();
    for p in parents {
        ops.push(Op::Dir(c(p)?));
    }
    Ok(())
}

fn build_ops(spec: &Spec) -> Result<Vec<Op>, String> {
    let mut ops = Vec::new();
    for dir in ["/proc", "/dev", "/dev/pts", "/tmp"] {
        ops.push(Op::Dir(c(&below("/newroot", Path::new(dir))?)?));
    }
    let mut tmpfs = spec.tmpfs.clone();
    tmpfs.extend([PathBuf::from("/tmp"), PathBuf::from("/dev/shm")]);
    for dir in &tmpfs {
        let target = below("/newroot", dir)?;
        push_parents(&mut ops, &target)?;
        ops.push(Op::Dir(c(&target)?));
        ops.push(Op::Tmpfs(c(&target)?));
    }
    for (link, target) in &spec.symlinks {
        let path = below("/newroot", link)?;
        push_parents(&mut ops, &path)?;
        let target = CString::new(target.as_os_str().as_bytes()).map_err(|e| e.to_string())?;
        ops.push(Op::Symlink(target, c(&path)?));
    }
    for (path, data) in &spec.files {
        let target = below("/newroot", path)?;
        push_parents(&mut ops, &target)?;
        ops.push(Op::File(c(&target)?, data.clone()));
    }
    // Outer paths first, so that an inner one is not covered by them.
    let mut binds = spec.binds.clone();
    binds.sort_by_key(|b| b.target.components().count());
    for b in &binds {
        // Resolved here, because in the child an absolute link would be
        // looked up in the wrong root.
        let source = b
            .source
            .canonicalize()
            .map_err(|e| format!("{}: {}", b.source.display(), e))?;
        let is_dir = source.is_dir();
        let target = below("/newroot", &b.target)?;
        push_parents(&mut ops, &target)?;
        ops.push(Op::Bind {
            source: c(&below("/oldroot", &source)?)?,
            target: c(&target)?,
            is_dir,
            access: b.access.clone(),
        });
    }
    Ok(ops)
}

fn command(spec: &Spec, stage: &StageCell) -> Result<Command, String> {
    let id = spec.identity.clone().unwrap_or_else(Identity::current);
    if id.uid == 0 {
        return Err("Refusing to run an app as root".into());
    }
    let plan = Plan {
        stage: stage.0,
        ops: build_ops(spec)?,
        cwd: c(&spec.cwd)?,
        network: spec.network,
        limits: spec.limits.clone(),
        identity: spec.identity.clone(),
        uid_map: format!("{0} {0} 1\n", id.uid).into_bytes(),
        gid_map: format!("{0} {0} 1\n", id.gid).into_bytes(),
        cgroup_procs: spec.cgroup_procs.as_deref().map(c).transpose()?,
        filter: seccomp::build(spec.network),
    };
    let mut cmd = Command::new(&spec.program);
    cmd.args(&spec.args)
        .env_clear()
        .envs(spec.env.iter().map(|(k, v)| (k, v)));
    unsafe { cmd.pre_exec(move || plan.enter()) };
    Ok(cmd)
}

fn explain(spec: &Spec, stage: &StageCell, e: io::Error) -> String {
    format!(
        "'{}' was not started: {} failed while {}",
        spec.program.display(),
        e,
        stage.name()
    )
}

/// Runs with the caller's terminal or files as standard input and output.
pub fn status(spec: &Spec) -> Result<ExitStatus, String> {
    let stage = StageCell::new().map_err(|e| e.to_string())?;
    command(spec, &stage)?
        .status()
        .map_err(|e| explain(spec, &stage, e))
}

/// Starts the program and returns while it runs. Killing the child ends
/// everything in the sandbox.
pub fn spawn(spec: &Spec) -> Result<Child, String> {
    let stage = StageCell::new().map_err(|e| e.to_string())?;
    command(spec, &stage)?
        .spawn()
        .map_err(|e| explain(spec, &stage, e))
}

pub fn output(spec: &Spec) -> Result<Output, String> {
    let stage = StageCell::new().map_err(|e| e.to_string())?;
    command(spec, &stage)?
        .stdin(Stdio::null())
        .output()
        .map_err(|e| explain(spec, &stage, e))
}

/// Exit code in the shell's convention: 128 plus the signal number if killed.
pub fn exit_code(status: ExitStatus) -> i32 {
    status
        .code()
        .unwrap_or_else(|| 128 + status.signal().unwrap_or(0))
}

/// Starts `/usr/bin/true` in a sandbox to find out whether this system can
/// isolate programs at all.
pub fn probe() -> Result<serde_json::Value, String> {
    let program = ["/usr/bin/true", "/bin/true"]
        .iter()
        .map(PathBuf::from)
        .find(|p| p.exists())
        .ok_or("No 'true' program to test with")?;
    let mut spec = crate::grants::base_spec(program);
    if unsafe { libc::geteuid() } == 0 {
        spec.identity = Some(crate::grants::NOBODY);
    }
    let out = output(&spec)?;
    if !out.status.success() {
        return Err(format!("Test program failed with {}", out.status));
    }
    Ok(json!({
        "isolation": true,
        "abstract_sockets_blocked": abstract_sockets_can_be_blocked(),
    }))
}
