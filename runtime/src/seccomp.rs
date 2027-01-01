//! The seccomp filter that every sandboxed process runs under.
//!
//! It refuses system calls that change the sandbox, reach other processes or
//! load code into the kernel. Without the network capability, no internet
//! socket can be created at all.

use libc::{c_int, c_long, sock_filter};

const LD_ABS: u16 = (libc::BPF_LD | libc::BPF_W | libc::BPF_ABS) as u16;
const JEQ: u16 = (libc::BPF_JMP | libc::BPF_JEQ | libc::BPF_K) as u16;
const JGE: u16 = (libc::BPF_JMP | libc::BPF_JGE | libc::BPF_K) as u16;
const JSET: u16 = (libc::BPF_JMP | libc::BPF_JSET | libc::BPF_K) as u16;
const RET: u16 = (libc::BPF_RET | libc::BPF_K) as u16;

// Offsets in `struct seccomp_data`. Arguments are 64-bit, little endian.
const OFF_NR: u32 = 0;
const OFF_ARCH: u32 = 4;
const fn off_arg(n: u32) -> u32 {
    16 + 8 * n
}

#[cfg(target_arch = "x86_64")]
const ARCH: u32 = 0xC000_003E;
#[cfg(target_arch = "aarch64")]
const ARCH: u32 = 0xC000_00B7;
#[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
compile_error!("the sandbox supports x86_64 and aarch64 only");

/// First system call number that this filter does not know. Newer calls are
/// reported as missing, so a new kernel does not open a hole.
const FIRST_UNKNOWN: u32 = 463;

const NEW_NAMESPACES: u32 = (libc::CLONE_NEWUSER
    | libc::CLONE_NEWNS
    | libc::CLONE_NEWPID
    | libc::CLONE_NEWNET
    | libc::CLONE_NEWIPC
    | libc::CLONE_NEWUTS
    | libc::CLONE_NEWCGROUP) as u32;

fn denied() -> Vec<c_long> {
    let mut v = vec![
        libc::SYS_mount,
        libc::SYS_umount2,
        libc::SYS_pivot_root,
        libc::SYS_chroot,
        libc::SYS_open_tree,
        libc::SYS_move_mount,
        libc::SYS_fsopen,
        libc::SYS_fsconfig,
        libc::SYS_fsmount,
        libc::SYS_fspick,
        libc::SYS_mount_setattr,
        libc::SYS_unshare,
        libc::SYS_setns,
        libc::SYS_ptrace,
        libc::SYS_process_vm_readv,
        libc::SYS_process_vm_writev,
        libc::SYS_pidfd_getfd,
        libc::SYS_kcmp,
        libc::SYS_kexec_load,
        libc::SYS_kexec_file_load,
        libc::SYS_init_module,
        libc::SYS_finit_module,
        libc::SYS_delete_module,
        libc::SYS_bpf,
        libc::SYS_perf_event_open,
        libc::SYS_userfaultfd,
        libc::SYS_io_uring_setup,
        libc::SYS_io_uring_enter,
        libc::SYS_io_uring_register,
        libc::SYS_add_key,
        libc::SYS_request_key,
        libc::SYS_keyctl,
        libc::SYS_open_by_handle_at,
        libc::SYS_name_to_handle_at,
        libc::SYS_fanotify_init,
        libc::SYS_reboot,
        libc::SYS_swapon,
        libc::SYS_swapoff,
        libc::SYS_acct,
        libc::SYS_quotactl,
        libc::SYS_syslog,
        libc::SYS_settimeofday,
        libc::SYS_clock_settime,
        libc::SYS_adjtimex,
        libc::SYS_clock_adjtime,
        libc::SYS_sethostname,
        libc::SYS_setdomainname,
        libc::SYS_vhangup,
        libc::SYS_personality,
        libc::SYS_move_pages,
        libc::SYS_mbind,
        libc::SYS_set_mempolicy,
        libc::SYS_migrate_pages,
    ];
    #[cfg(target_arch = "x86_64")]
    v.extend([
        libc::SYS_iopl,
        libc::SYS_ioperm,
        libc::SYS_modify_ldt,
        libc::SYS_uselib,
        libc::SYS__sysctl,
    ]);
    v
}

fn stmt(code: u16, k: u32) -> sock_filter {
    sock_filter {
        code,
        jt: 0,
        jf: 0,
        k,
    }
}

fn jump(code: u16, k: u32, jt: u8, jf: u8) -> sock_filter {
    sock_filter { code, jt, jf, k }
}

fn errno(e: c_int) -> sock_filter {
    stmt(RET, libc::SECCOMP_RET_ERRNO | e as u32)
}

pub fn build(allow_network: bool) -> Vec<sock_filter> {
    let allow = stmt(RET, libc::SECCOMP_RET_ALLOW);
    let mut p = vec![
        stmt(LD_ABS, OFF_ARCH),
        jump(JEQ, ARCH, 1, 0),
        stmt(RET, libc::SECCOMP_RET_KILL_PROCESS),
        stmt(LD_ABS, OFF_NR),
        // Also catches the x32 calls, which have bit 30 set.
        jump(JGE, FIRST_UNKNOWN, 0, 1),
        errno(libc::ENOSYS),
        // clone3 passes its flags in memory, where a filter cannot look. The C
        // library falls back to clone when it is missing.
        jump(JEQ, libc::SYS_clone3 as u32, 0, 1),
        errno(libc::ENOSYS),
    ];
    for nr in denied() {
        p.push(jump(JEQ, nr as u32, 0, 1));
        p.push(errno(libc::EPERM));
    }

    // clone: no new namespaces.
    p.push(jump(JEQ, libc::SYS_clone as u32, 0, 4));
    p.push(stmt(LD_ABS, off_arg(0)));
    p.push(jump(JSET, NEW_NAMESPACES, 0, 1));
    p.push(errno(libc::EPERM));
    p.push(allow);

    // ioctl: no typing into the terminal that started the app.
    p.push(jump(JEQ, libc::SYS_ioctl as u32, 0, 5));
    p.push(stmt(LD_ABS, off_arg(1)));
    p.push(jump(JEQ, libc::TIOCSTI as u32, 1, 0));
    p.push(jump(JEQ, libc::TIOCLINUX as u32, 0, 1));
    p.push(errno(libc::EPERM));
    p.push(allow);

    // socket: local sockets always, internet and route queries if granted.
    if allow_network {
        p.push(jump(JEQ, libc::SYS_socket as u32, 0, 9));
        p.push(stmt(LD_ABS, off_arg(0)));
        p.push(jump(JEQ, libc::AF_UNIX as u32, 6, 0));
        p.push(jump(JEQ, libc::AF_INET as u32, 5, 0));
        p.push(jump(JEQ, libc::AF_INET6 as u32, 4, 0));
        // AF_NETLINK only for NETLINK_ROUTE, which address lookup uses.
        p.push(jump(JEQ, libc::AF_NETLINK as u32, 0, 2));
        p.push(stmt(LD_ABS, off_arg(2)));
        p.push(jump(JEQ, libc::NETLINK_ROUTE as u32, 1, 0));
        p.push(errno(libc::EACCES));
        p.push(allow);
    } else {
        p.push(jump(JEQ, libc::SYS_socket as u32, 0, 4));
        p.push(stmt(LD_ABS, off_arg(0)));
        p.push(jump(JEQ, libc::AF_UNIX as u32, 1, 0));
        p.push(errno(libc::EACCES));
        p.push(allow);
    }
    p.push(allow);
    p
}
