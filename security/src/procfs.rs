//! Reads processes, their open files and network sockets from `/proc`.

use serde::Serialize;
use std::collections::HashMap;
use std::fs;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize)]
pub struct Process {
    pub pid: i32,
    pub parent: i32,
    pub uid: u32,
    pub name: String,
    /// Program file. Ends in ` (deleted)` if it was removed while running.
    /// Empty for kernel threads and for processes we may not look at.
    pub exe: String,
}

pub fn process(pid: i32) -> Option<Process> {
    let dir = PathBuf::from(format!("/proc/{}", pid));
    let status = fs::read_to_string(dir.join("status")).ok()?;
    let field = |key: &str| {
        status
            .lines()
            .find_map(|l| l.strip_prefix(key))
            .map(str::trim)
    };
    Some(Process {
        pid,
        parent: field("PPid:")?.parse().ok()?,
        uid: field("Uid:")?.split_whitespace().nth(1)?.parse().ok()?,
        name: field("Name:")?.to_string(),
        exe: fs::read_link(dir.join("exe"))
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default(),
    })
}

pub fn processes() -> Vec<Process> {
    let mut out: Vec<Process> = fs::read_dir("/proc")
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().to_str()?.parse().ok())
        .filter_map(process)
        .collect();
    out.sort_by_key(|p| p.pid);
    out
}

/// What the process's file descriptors point to.
pub fn open_files(pid: i32) -> Vec<PathBuf> {
    fs::read_dir(format!("/proc/{}/fd", pid))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| fs::read_link(e.path()).ok())
        .collect()
}

fn socket_inode(link: &Path) -> Option<u64> {
    let b = link.as_os_str().as_bytes();
    std::str::from_utf8(b.strip_prefix(b"socket:[")?.strip_suffix(b"]")?)
        .ok()?
        .parse()
        .ok()
}

/// A temporary or shared-memory location, where no installed program lives.
pub fn is_temp_path(path: &str) -> bool {
    ["/tmp/", "/var/tmp/", "/dev/shm/", "/memfd:"]
        .iter()
        .any(|p| path.starts_with(p))
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize)]
pub struct Socket {
    pub protocol: &'static str,
    pub local_ip: IpAddr,
    pub local_port: u16,
    pub remote_ip: IpAddr,
    pub remote_port: u16,
    pub state: &'static str,
    #[serde(skip)]
    pub inode: u64,
}

impl Socket {
    /// Has a peer, as opposed to waiting for connections.
    pub fn is_connected(&self) -> bool {
        self.remote_port != 0
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Connection {
    #[serde(flatten)]
    pub socket: Socket,
    /// `None` if it belongs to a process that we may not look at.
    pub process: Option<Process>,
}

/// Addresses are words in the byte order of the processor.
fn parse_address(text: &str) -> Option<(IpAddr, u16)> {
    let (ip, port) = text.split_once(':')?;
    let port = u16::from_str_radix(port, 16).ok()?;
    let words: Vec<u32> = (0..ip.len() / 8)
        .map(|i| u32::from_str_radix(ip.get(i * 8..i * 8 + 8)?, 16).ok())
        .collect::<Option<_>>()?;
    let ip = match words.as_slice() {
        [w] => IpAddr::V4(Ipv4Addr::from(w.to_ne_bytes())),
        [a, b, c, d] => {
            let mut bytes = [0u8; 16];
            for (i, w) in [a, b, c, d].into_iter().enumerate() {
                bytes[i * 4..i * 4 + 4].copy_from_slice(&w.to_ne_bytes());
            }
            let v6 = Ipv6Addr::from(bytes);
            v6.to_ipv4_mapped().map_or(IpAddr::V6(v6), IpAddr::V4)
        }
        _ => return None,
    };
    Some((ip, port))
}

fn tcp_state(code: &str) -> &'static str {
    match code {
        "01" => "established",
        "02" => "syn-sent",
        "03" => "syn-received",
        "04" | "05" => "closing",
        "06" => "time-wait",
        "07" => "closed",
        "08" => "close-wait",
        "09" | "0B" => "closing",
        "0A" => "listening",
        _ => "other",
    }
}

pub fn parse_sockets(protocol: &'static str, text: &str) -> Vec<Socket> {
    text.lines()
        .skip(1)
        .filter_map(|line| {
            let f: Vec<&str> = line.split_whitespace().collect();
            let (local_ip, local_port) = parse_address(f.get(1)?)?;
            let (remote_ip, remote_port) = parse_address(f.get(2)?)?;
            Some(Socket {
                protocol,
                local_ip,
                local_port,
                remote_ip,
                remote_port,
                state: if protocol == "tcp" {
                    tcp_state(f.get(3)?)
                } else {
                    "datagram"
                },
                inode: f.get(9)?.parse().ok()?,
            })
        })
        .collect()
}

/// Every TCP and UDP socket with the process that holds it.
pub fn connections() -> Vec<Connection> {
    let mut owner: HashMap<u64, i32> = HashMap::new();
    let all = processes();
    for p in &all {
        for inode in open_files(p.pid).iter().filter_map(|l| socket_inode(l)) {
            owner.entry(inode).or_insert(p.pid);
        }
    }
    let by_pid: HashMap<i32, &Process> = all.iter().map(|p| (p.pid, p)).collect();
    let mut out = Vec::new();
    for (protocol, file) in [
        ("tcp", "tcp"),
        ("tcp", "tcp6"),
        ("udp", "udp"),
        ("udp", "udp6"),
    ] {
        let text = fs::read_to_string(format!("/proc/net/{}", file)).unwrap_or_default();
        out.extend(parse_sockets(protocol, &text).into_iter().map(|socket| {
            let process = owner
                .get(&socket.inode)
                .and_then(|pid| by_pid.get(pid))
                .map(|p| (*p).clone());
            Connection { socket, process }
        }));
    }
    out
}

/// Bytes sent and received so far on each TCP socket, by inode. `/proc` does
/// not have them, so this asks `ss` from iproute2.
pub fn tcp_counters() -> Result<HashMap<u64, (u64, u64)>, String> {
    let out = std::process::Command::new("ss")
        .args(["-tinHOe"])
        .output()
        .map_err(|e| format!("Cannot run ss (package iproute2): {}", e))?;
    if !out.status.success() {
        return Err("ss failed".into());
    }
    Ok(parse_counters(&String::from_utf8_lossy(&out.stdout)))
}

fn parse_counters(text: &str) -> HashMap<u64, (u64, u64)> {
    text.lines()
        .filter_map(|line| {
            let value = |key: &str| {
                line.split_whitespace()
                    .find_map(|w| w.strip_prefix(key)?.parse::<u64>().ok())
            };
            Some((
                value("ino:")?,
                (
                    value("bytes_sent:").unwrap_or(0),
                    value("bytes_received:").unwrap_or(0),
                ),
            ))
        })
        .collect()
}

#[derive(Debug, Clone, Serialize)]
pub struct InterfaceTotals {
    pub interface: String,
    pub received_bytes: u64,
    pub sent_bytes: u64,
}

pub fn interface_totals() -> Vec<InterfaceTotals> {
    fs::read_to_string("/proc/net/dev")
        .unwrap_or_default()
        .lines()
        .skip(2)
        .filter_map(|line| {
            let (name, rest) = line.split_once(':')?;
            let f: Vec<u64> = rest
                .split_whitespace()
                .filter_map(|n| n.parse().ok())
                .collect();
            Some(InterfaceTotals {
                interface: name.trim().to_string(),
                received_bytes: *f.first()?,
                sent_bytes: *f.get(8)?,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{TcpListener, TcpStream};

    #[test]
    fn own_connection_is_found_with_its_process() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let client = TcpStream::connect(("127.0.0.1", port)).unwrap();
        let all = connections();
        let me = std::process::id() as i32;
        let found = all
            .iter()
            .find(|c| c.socket.remote_port == port && c.socket.state == "established")
            .unwrap();
        assert_eq!(found.socket.local_port, client.local_addr().unwrap().port());
        assert_eq!(found.socket.remote_ip.to_string(), "127.0.0.1");
        assert_eq!(found.process.as_ref().unwrap().pid, me);
        let listening = all
            .iter()
            .any(|c| c.socket.local_port == port && c.socket.state == "listening");
        assert!(listening);
    }
}
