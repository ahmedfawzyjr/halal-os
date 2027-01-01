//! Gives an app a private X11 socket.
//!
//! The app connects to a proxy, which replaces the credentials in the first
//! message with the ones chosen here. With the clipboard permission it then
//! only passes bytes on.
//!
//! Without that permission two things change. The app gets an "untrusted"
//! cookie, so the X server's SECURITY extension keeps other programs' windows
//! and key presses from it. And because that extension does not cover the
//! clipboard, the proxy reads the app's requests and answers every attempt to
//! read a selection with "nothing there".

use std::env;
use std::fs;
use std::io::{self, BufReader, BufWriter, Read, Write};
use std::net::Shutdown;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

const PROTOCOL: &[u8] = b"MIT-MAGIC-COOKIE-1";
/// The longest credentials that the first message may announce.
const MAX_SETUP_FIELD: usize = 1024;

/// A display of the local machine, such as `:0`.
pub struct Display {
    number: u32,
}

impl Display {
    pub fn parse(text: &str) -> Option<Self> {
        let rest = text
            .strip_prefix("unix:")
            .or_else(|| text.strip_prefix(':'))?;
        let number = rest.split('.').next()?.parse().ok()?;
        Some(Self { number })
    }

    pub fn name(&self) -> String {
        format!(":{}", self.number)
    }

    pub fn socket_path(&self) -> PathBuf {
        PathBuf::from(format!("/tmp/.X11-unix/X{}", self.number))
    }
}

/// Finds the cookie for a display in an Xauthority file.
fn find_cookie(data: &[u8], display: u32) -> Option<Vec<u8>> {
    fn field<'a>(rest: &mut &'a [u8]) -> Option<&'a [u8]> {
        let len = u16::from_be_bytes([*rest.first()?, *rest.get(1)?]) as usize;
        let value = rest.get(2..2 + len)?;
        *rest = &rest[2 + len..];
        Some(value)
    }
    let mut rest = data;
    let wanted = display.to_string();
    while rest.len() > 2 {
        rest = &rest[2..]; // Address family.
        let _address = field(&mut rest)?;
        let number = field(&mut rest)?;
        let name = field(&mut rest)?;
        let cookie = field(&mut rest)?;
        if (number.is_empty() || number == wanted.as_bytes()) && name == PROTOCOL {
            return Some(cookie.to_vec());
        }
    }
    None
}

fn authority_file() -> Option<PathBuf> {
    env::var_os("XAUTHORITY")
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|h| PathBuf::from(h).join(".Xauthority")))
        .filter(|p| p.exists())
}

/// Asks the X server for a cookie of an untrusted client.
fn untrusted_cookie(display: &Display, dir: &Path) -> Result<Vec<u8>, String> {
    let file = dir.join("untrusted-xauth");
    let out = Command::new("xauth")
        .arg("-f")
        .arg(&file)
        .arg("generate")
        .arg(display.name())
        .args(["MIT-MAGIC-COOKIE-1", "untrusted", "timeout", "0"])
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("xauth is needed to hide the clipboard: {}", e))?;
    let cookie = fs::read(&file)
        .ok()
        .and_then(|d| find_cookie(&d, display.number));
    let _ = fs::remove_file(&file);
    cookie.ok_or_else(|| {
        format!(
            "The X server cannot hide the clipboard from this app (no SECURITY extension?): {}",
            String::from_utf8_lossy(&out.stderr).trim()
        )
    })
}

pub struct Proxy {
    socket: PathBuf,
    stop: Arc<AtomicBool>,
}

fn pad(len: usize) -> usize {
    len.div_ceil(4) * 4
}

/// Sends the client's first message with our credentials instead of its own.
/// Returns whether the client uses big-endian numbers.
fn forward_setup(
    client: &mut UnixStream,
    server: &mut UnixStream,
    cookie: &[u8],
) -> io::Result<bool> {
    let bad = || io::Error::from(io::ErrorKind::InvalidData);
    let mut head = [0u8; 12];
    client.read_exact(&mut head)?;
    let big = match head[0] {
        b'B' => true,
        b'l' => false,
        _ => return Err(bad()),
    };
    let get = |i: usize| {
        let b = [head[i], head[i + 1]];
        if big {
            u16::from_be_bytes(b) as usize
        } else {
            u16::from_le_bytes(b) as usize
        }
    };
    let (name, data) = (get(6), get(8));
    if name > MAX_SETUP_FIELD || data > MAX_SETUP_FIELD {
        return Err(bad());
    }
    client.read_exact(&mut vec![0u8; pad(name) + pad(data)])?;
    let put = |n: usize| {
        if big {
            (n as u16).to_be_bytes()
        } else {
            (n as u16).to_le_bytes()
        }
    };
    let protocol: &[u8] = if cookie.is_empty() { &[] } else { PROTOCOL };
    let mut out = head.to_vec();
    out[6..8].copy_from_slice(&put(protocol.len()));
    out[8..10].copy_from_slice(&put(cookie.len()));
    for part in [protocol, cookie] {
        out.extend_from_slice(part);
        out.resize(pad(out.len()), 0);
    }
    server.write_all(&out)?;
    Ok(big)
}

const SET_SELECTION_OWNER: u8 = 22;
const CONVERT_SELECTION: u8 = 24;
const SEND_EVENT: u8 = 25;
const NO_OPERATION: u8 = 127;
const SELECTION_NOTIFY: u8 = 31;

/// Rewrites one request that touches a selection. Each request is replaced by
/// exactly one other, because client and server both count them.
fn replace_selection_request(request: &[u8], big: bool) -> Vec<u8> {
    if request[0] != CONVERT_SELECTION || request.len() < 24 {
        let mut noop = request.to_vec();
        noop[0] = NO_OPERATION;
        return noop;
    }
    let units: u16 = 11;
    let length = if big {
        units.to_be_bytes()
    } else {
        units.to_le_bytes()
    };
    let window = &request[4..8];
    let mut out = vec![SEND_EVENT, 0, length[0], length[1]];
    out.extend_from_slice(window);
    out.extend([0; 4]); // No event mask: goes to the window's own client.
    out.extend([SELECTION_NOTIFY, 0, 0, 0]);
    out.extend_from_slice(&request[20..24]); // time
    out.extend_from_slice(window);
    out.extend_from_slice(&request[8..16]); // selection and target
    out.extend([0; 4]); // property None: there is no selection
    out.extend([0; 8]);
    out
}

/// Passes requests on one by one without letting selection requests through.
fn filter_requests(client: impl Read, server: impl Write, big: bool) -> io::Result<()> {
    let mut client = BufReader::new(client);
    let mut server = BufWriter::new(server);
    let bad = || io::Error::from(io::ErrorKind::InvalidData);
    loop {
        let mut head = [0u8; 4];
        client.read_exact(&mut head)?;
        let short = if big {
            u16::from_be_bytes([head[2], head[3]])
        } else {
            u16::from_le_bytes([head[2], head[3]])
        };
        let mut start = head.to_vec();
        let length = if short == 0 {
            // A request above 256 KiB has its real length in the next word.
            let mut long = [0u8; 4];
            client.read_exact(&mut long)?;
            start.extend(long);
            if big {
                u32::from_be_bytes(long)
            } else {
                u32::from_le_bytes(long)
            }
        } else {
            short.into()
        };
        let total = u64::from(length) * 4;
        let rest = total.checked_sub(start.len() as u64).ok_or_else(bad)?;
        if matches!(head[0], SET_SELECTION_OWNER | CONVERT_SELECTION) {
            // Both are 24 bytes or less. Anything else is not a real one.
            if short == 0 || total > 24 {
                return Err(bad());
            }
            start.resize(total as usize, 0);
            client.read_exact(&mut start[4..])?;
            server.write_all(&replace_selection_request(&start, big))?;
        } else {
            server.write_all(&start)?;
            if io::copy(&mut client.by_ref().take(rest), &mut server)? != rest {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
        }
        if client.buffer().is_empty() {
            server.flush()?;
        }
    }
}

fn pass_on(
    mut client: UnixStream,
    target: &Path,
    cookie: &[u8],
    hide_selections: bool,
) -> io::Result<()> {
    let mut server = UnixStream::connect(target)?;
    let big = forward_setup(&mut client, &mut server, cookie)?;
    let (mut client2, mut server2) = (client.try_clone()?, server.try_clone()?);
    let back = std::thread::spawn(move || {
        let _ = io::copy(&mut server2, &mut client2);
        let _ = client2.shutdown(Shutdown::Both);
    });
    if hide_selections {
        let _ = filter_requests(&client, &server, big);
    } else {
        let _ = io::copy(&mut client, &mut server);
    }
    let _ = server.shutdown(Shutdown::Both);
    let _ = back.join();
    Ok(())
}

impl Proxy {
    /// `untrusted` decides which cookie the app connects with. `uid` is the
    /// user that the app runs as.
    pub fn start(display: &Display, dir: &Path, untrusted: bool, uid: u32) -> Result<Self, String> {
        let target = display.socket_path();
        if !target.exists() {
            return Err(format!("There is no X server at {}", target.display()));
        }
        let cookie = if untrusted {
            untrusted_cookie(display, dir)?
        } else {
            authority_file()
                .and_then(|p| fs::read(p).ok())
                .and_then(|d| find_cookie(&d, display.number))
                .unwrap_or_default()
        };
        let socket = dir.join("x11");
        let listener = UnixListener::bind(&socket).map_err(|e| e.to_string())?;
        // The directory is private to the app's user already.
        fs::set_permissions(&socket, fs::Permissions::from_mode(0o600))
            .and_then(|_| std::os::unix::fs::chown(&socket, Some(uid), None))
            .map_err(|e| e.to_string())?;
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                if stopped.load(Ordering::SeqCst) {
                    break;
                }
                let (target, cookie) = (target.clone(), cookie.clone());
                std::thread::spawn(move || {
                    let _ = pass_on(stream, &target, &cookie, untrusted);
                });
            }
        });
        Ok(Self { socket, stop })
    }

    pub fn socket(&self) -> &Path {
        &self.socket
    }
}

impl Drop for Proxy {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        // Wakes the accept loop so that it sees the flag.
        let _ = UnixStream::connect(&self.socket);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(number: &str, cookie: &[u8]) -> Vec<u8> {
        let mut v = vec![1, 0];
        for f in [b"host", number.as_bytes(), PROTOCOL, cookie] {
            v.extend((f.len() as u16).to_be_bytes());
            v.extend(f);
        }
        v
    }

    #[test]
    fn cookie_is_found_by_display_number() {
        let mut data = entry("7", &[7; 16]);
        data.extend(entry("0", &[9; 16]));
        assert_eq!(find_cookie(&data, 0).unwrap(), vec![9; 16]);
        assert!(find_cookie(&data, 3).is_none());
        assert!(find_cookie(&data[..data.len() - 1], 0).is_none());
    }

    #[test]
    fn selection_requests_are_answered_with_nothing() {
        let word = |n: u32| n.to_le_bytes();
        let mut input = Vec::new();
        // An ordinary request, a long one, ConvertSelection, SetSelectionOwner.
        input.extend([8, 0, 2, 0, 1, 2, 3, 4]);
        input.extend([72, 0, 0, 0]);
        input.extend(word(3));
        input.extend([9; 4]);
        input.extend([CONVERT_SELECTION, 0, 6, 0]);
        for n in [0xA1, 1, 31, 0xB2, 77] {
            input.extend(word(n));
        }
        input.extend([SET_SELECTION_OWNER, 0, 4, 0]);
        input.extend([0; 12]);
        let mut out = Vec::new();
        assert!(filter_requests(input.as_slice(), &mut out, false).is_err()); // end of input
        assert_eq!(out[..20], input[..20]);
        let event = &out[20..64];
        assert_eq!(event[..4], [SEND_EVENT, 0, 11, 0]);
        assert_eq!(event[4..8], word(0xA1));
        assert_eq!(event[12], SELECTION_NOTIFY);
        assert_eq!(event[32..36], word(0), "property must be None");
        assert_eq!(out[64], NO_OPERATION);
        assert_eq!(out.len(), 80);
    }

    #[test]
    fn client_credentials_are_replaced() {
        let (mut app, mut client) = UnixStream::pair().unwrap();
        let (mut server, mut x) = UnixStream::pair().unwrap();
        // Little endian, protocol 11, with its own 3-byte name and 5-byte data.
        app.write_all(&[b'l', 0, 11, 0, 0, 0, 3, 0, 5, 0, 0, 0])
            .unwrap();
        app.write_all(b"abc\0hello\0\0\0").unwrap();
        forward_setup(&mut client, &mut server, &[5; 16]).unwrap();
        let mut got = vec![0u8; 12 + 20 + 16];
        x.read_exact(&mut got).unwrap();
        assert_eq!(&got[6..10], &[18, 0, 16, 0]);
        assert_eq!(&got[12..30], PROTOCOL);
        assert_eq!(&got[32..], &[5; 16]);
    }
}
