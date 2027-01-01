//! The filtering HTTP proxy, its optional way out through Tor, and the small
//! control API the Safa extension and the Halal OS settings use.

use crate::{
    hex_decode, hex_encode, pbkdf2_key, strip_tracker_scripts, ParentalPolicy, SafaBrowserEngine,
};
use chrono::Timelike;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream, ToSocketAddrs};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;
use url::Url;

/// Where the Tor service of the system listens.
pub const TOR: &str = "127.0.0.1:9050";
const MAX_HTML: u64 = 8 * 1024 * 1024;
const MAX_HEADERS: u64 = 256 * 1024;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Settings {
    #[serde(default)]
    pub tor: bool,
    #[serde(default)]
    pub parental: Option<ParentalPolicy>,
}

pub struct Proxy {
    pub engine: SafaBrowserEngine,
    pub settings: Mutex<Settings>,
    /// Where the settings are kept; None keeps them in memory only.
    pub path: Option<PathBuf>,
    pub tor_address: String,
    /// The browser extension's origin (HALAL_ALLOWED_ORIGINS) beside the desktop's own pages.
    pub origins: Vec<String>,
}

impl Proxy {
    pub fn new(
        engine: SafaBrowserEngine,
        path: Option<PathBuf>,
        tor_address: &str,
    ) -> Result<Self, String> {
        let settings = match path.as_ref().filter(|p| p.exists()) {
            // A damaged file must not silently switch the parental controls off
            Some(p) => serde_json::from_str(&fs::read_to_string(p).map_err(|e| e.to_string())?)
                .map_err(|e| format!("{}: {e}", p.display()))?,
            None => Settings::default(),
        };
        Ok(Self {
            engine,
            settings: Mutex::new(settings),
            path,
            tor_address: tor_address.into(),
            origins: std::env::var("HALAL_ALLOWED_ORIGINS")
                .unwrap_or_default()
                .split(',')
                .map(|o| o.trim().to_string())
                .filter(|o| !o.is_empty())
                .collect(),
        })
    }

    fn save(&self, settings: &Settings) -> Result<(), String> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        let temporary = path.with_extension("new");
        fs::write(
            &temporary,
            serde_json::to_vec_pretty(settings).map_err(|e| e.to_string())?,
        )
        .and_then(|_| fs::rename(&temporary, path))
        .map_err(|e| e.to_string())
    }

    fn snapshot(&self) -> Settings {
        self.settings
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// The filter, then the parental rules. Err: category and reason.
    pub fn check(&self, url: &str) -> Result<(), (String, String)> {
        let decision = self.engine.evaluate_and_log(url);
        if !decision.allowed {
            return Err((
                decision.category.unwrap_or_default(),
                decision.reason.unwrap_or_default(),
            ));
        }
        match self.snapshot().parental {
            Some(policy) => policy.check(url, chrono::Local::now().hour() as u8),
            None => Ok(()),
        }
    }

    fn tor_ready(&self) -> bool {
        TcpStream::connect(&self.tor_address).is_ok()
    }

    fn systemctl(verb: &str) -> bool {
        std::process::Command::new("systemctl")
            .args(["--no-ask-password", verb, "tor.service"])
            .status()
            .is_ok_and(|s| s.success())
    }

    /// The service stays off until it is wanted; a polkit rule lets this one unit be started.
    fn start_tor(&self) -> bool {
        if self.tor_ready() {
            return true;
        }
        Self::systemctl("start")
            && (0..40).any(|_| {
                thread::sleep(Duration::from_millis(500));
                self.tor_ready()
            })
    }

    fn connect(&self, host: &str, port: u16) -> io::Result<TcpStream> {
        if self.snapshot().tor {
            return socks5_connect(&self.tor_address, host, port); // never falls back to a direct line
        }
        let mut last = io::Error::new(io::ErrorKind::NotFound, "no address for this name");
        for address in (host, port).to_socket_addrs()? {
            match TcpStream::connect_timeout(&address, Duration::from_secs(10)) {
                Ok(stream) => return Ok(stream),
                Err(e) => last = e,
            }
        }
        Err(last)
    }
}

/// Asks the Tor service to connect. It resolves the name itself, so no DNS query leaks.
pub fn socks5_connect(proxy: &str, host: &str, port: u16) -> io::Result<TcpStream> {
    let bad = |what: &str| io::Error::other(what.to_string());
    let host = host.trim_start_matches('[').trim_end_matches(']');
    if host.is_empty() || host.len() > 255 {
        return Err(bad("invalid host name"));
    }
    let mut stream = TcpStream::connect(proxy)?;
    stream.set_read_timeout(Some(Duration::from_secs(60)))?;
    stream.write_all(&[5, 1, 0])?;
    let mut reply = [0u8; 2];
    stream.read_exact(&mut reply)?;
    if reply != [5, 0] {
        return Err(bad("the Tor service refused the connection"));
    }
    let mut request = vec![5, 1, 0, 3, host.len() as u8];
    request.extend_from_slice(host.as_bytes());
    request.extend_from_slice(&port.to_be_bytes());
    stream.write_all(&request)?;
    let mut head = [0u8; 4];
    stream.read_exact(&mut head)?;
    if head[1] != 0 {
        return Err(bad("Tor could not reach the site"));
    }
    let rest = match head[3] {
        1 => 4,
        4 => 16,
        3 => {
            let mut length = [0u8; 1];
            stream.read_exact(&mut length)?;
            length[0] as usize
        }
        _ => return Err(bad("unexpected reply from Tor")),
    };
    stream.read_exact(&mut vec![0u8; rest + 2])?;
    stream.set_read_timeout(None)?;
    Ok(stream)
}

fn respond(client: &mut TcpStream, status: &str, kind: &str, body: &[u8], extra: &str) {
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-store\r\n{extra}Connection: close\r\n\r\n",
        body.len()
    );
    let _ = client
        .write_all(head.as_bytes())
        .and_then(|_| client.write_all(body));
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn blocked_page(url: &str, category: &str, reason: &str) -> String {
    format!(
        "<!DOCTYPE html><html><head><meta charset=\"utf-8\"><title>Blocked by Safa</title></head>\
         <body style=\"font-family:sans-serif;max-width:40rem;margin:4rem auto\"><h1>Blocked by Safa</h1>\
         <p>{}</p><p><strong>{}</strong>: {}</p></body></html>",
        escape(url), escape(category), escape(reason)
    )
}

struct Request {
    method: String,
    target: String,
    headers: Vec<(String, String)>,
}

impl Request {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
}

/// Reads a first line and headers; None when the other side closed or sent nonsense.
fn read_head(reader: &mut impl BufRead) -> Option<(String, Vec<(String, String)>)> {
    let mut limited = reader.take(MAX_HEADERS);
    let mut line = Vec::new();
    let mut next = |limited: &mut io::Take<_>| -> Option<String> {
        line.clear();
        BufRead::read_until(limited, b'\n', &mut line)
            .ok()
            .filter(|n| *n > 0)?;
        // Latin-1, so that unusual bytes survive unchanged
        Some(
            line.iter()
                .map(|b| *b as char)
                .collect::<String>()
                .trim_end()
                .to_string(),
        )
    };
    let first = next(&mut limited)?;
    let mut headers = Vec::new();
    loop {
        let text = next(&mut limited)?;
        if text.is_empty() {
            return Some((first, headers));
        }
        let (name, value) = text.split_once(':')?;
        headers.push((name.trim().to_string(), value.trim().to_string()));
    }
}

fn latin1(text: &str) -> Vec<u8> {
    text.chars().map(|c| c as u32 as u8).collect()
}

fn copy_chunked(
    reader: &mut impl BufRead,
    out: &mut impl Write,
    keep_framing: bool,
    limit: u64,
) -> io::Result<()> {
    let mut total = 0u64;
    loop {
        let mut line = String::new();
        reader.read_line(&mut line)?;
        let size = u64::from_str_radix(line.trim().split(';').next().unwrap_or(""), 16)
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "bad chunk"))?;
        total = total.saturating_add(size);
        if total > limit {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "body too large"));
        }
        if keep_framing {
            out.write_all(line.as_bytes())?;
        }
        if size == 0 {
            loop {
                let mut trailer = String::new();
                reader.read_line(&mut trailer)?;
                if keep_framing {
                    out.write_all(if trailer.is_empty() {
                        b"\r\n"
                    } else {
                        trailer.as_bytes()
                    })?;
                }
                if trailer.trim().is_empty() {
                    return Ok(());
                }
            }
        }
        if io::copy(&mut reader.take(size), out)? != size {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        let mut end = [0u8; 2];
        reader.read_exact(&mut end)?;
        if keep_framing {
            out.write_all(&end)?;
        }
    }
}

pub fn handle_proxy_client(mut client: TcpStream, proxy: &Proxy) {
    let _ = client.set_read_timeout(Some(Duration::from_secs(30)));
    let Ok(mut reader) = client.try_clone().map(BufReader::new) else {
        return;
    };
    let Some((line, headers)) = read_head(&mut reader) else {
        return;
    };
    let mut parts = line.split_whitespace();
    let (Some(method), Some(target)) = (parts.next(), parts.next()) else {
        return;
    };
    let request = Request {
        method: method.to_ascii_uppercase(),
        target: target.to_string(),
        headers,
    };

    if request.target.starts_with('/') {
        return control(&mut client, &mut reader, &request, proxy);
    }
    let connect = request.method == "CONNECT";
    let url = if connect {
        format!("https://{}", request.target)
    } else {
        request.target.clone()
    };
    let Some((parsed, host)) = Url::parse(&url)
        .ok()
        .and_then(|u| u.host_str().map(str::to_string).map(|h| (u, h)))
    else {
        return respond(
            &mut client,
            "400 Bad Request",
            "text/plain",
            b"Invalid address",
            "",
        );
    };
    if let Err((category, reason)) = proxy.check(&url) {
        return respond(
            &mut client,
            "403 Forbidden",
            "text/html; charset=utf-8",
            blocked_page(&url, &category, &reason).as_bytes(),
            "",
        );
    }
    let port = parsed.port_or_known_default().unwrap_or(80);
    let mut upstream = match proxy.connect(&host, port) {
        Ok(stream) => stream,
        Err(e) => {
            return respond(
                &mut client,
                "502 Bad Gateway",
                "text/plain; charset=utf-8",
                format!("{host}: {e}").as_bytes(),
                "",
            )
        }
    };
    if connect {
        // A tunnel may be silent for as long as the site likes
        let _ = client.set_read_timeout(None);
        let _ = client.write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n");
        let (Ok(mut to_site), Ok(mut to_client)) = (upstream.try_clone(), client.try_clone())
        else {
            return;
        };
        let sending = thread::spawn(move || {
            let _ = io::copy(&mut reader, &mut to_site); // the reader may already hold the first bytes
            let _ = to_site.shutdown(Shutdown::Write);
        });
        let _ = io::copy(&mut upstream, &mut to_client);
        let _ = client.shutdown(Shutdown::Both);
        let _ = sending.join();
        return;
    }
    let _ = upstream.set_read_timeout(Some(Duration::from_secs(120)));
    let _ = forward(
        &mut client,
        &mut reader,
        &mut upstream,
        &request,
        &parsed,
        &proxy.engine,
    );
}

fn forward(
    client: &mut TcpStream,
    reader: &mut BufReader<TcpStream>,
    upstream: &mut TcpStream,
    request: &Request,
    url: &Url,
    engine: &SafaBrowserEngine,
) -> io::Result<()> {
    let path = &url[url::Position::BeforePath..url::Position::AfterQuery];
    let mut head = format!("{} {} HTTP/1.1\r\n", request.method, path);
    for (name, value) in &request.headers {
        let low = name.to_ascii_lowercase();
        // Pages must arrive uncompressed so that tracker scripts can be taken out
        if !matches!(
            low.as_str(),
            "proxy-connection"
                | "connection"
                | "proxy-authorization"
                | "accept-encoding"
                | "upgrade"
        ) {
            head.push_str(&format!("{name}: {value}\r\n"));
        }
    }
    head.push_str("Accept-Encoding: identity\r\nConnection: close\r\n\r\n");
    upstream.write_all(&latin1(&head))?;
    if request
        .header("expect")
        .is_some_and(|v| v.eq_ignore_ascii_case("100-continue"))
    {
        client.write_all(b"HTTP/1.1 100 Continue\r\n\r\n")?;
    }
    if request.header("transfer-encoding").is_some() {
        copy_chunked(reader, upstream, true, u64::MAX)?;
    } else if let Some(length) = request
        .header("content-length")
        .and_then(|v| v.parse().ok())
    {
        io::copy(&mut reader.take(length), upstream)?;
    }

    let mut answer = BufReader::new(upstream);
    let (status, headers) = loop {
        let Some((status, headers)) = read_head(&mut answer) else {
            respond(
                client,
                "502 Bad Gateway",
                "text/plain",
                b"The site sent no valid answer",
                "",
            );
            return Ok(());
        };
        if !status
            .split(' ')
            .nth(1)
            .is_some_and(|code| code.starts_with('1'))
        {
            break (status, headers);
        }
    };
    let find = |name: &str| {
        headers
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.to_ascii_lowercase())
    };
    let length: Option<u64> = find("content-length").and_then(|v| v.parse().ok());
    let chunked = find("transfer-encoding").is_some_and(|v| v.contains("chunked"));
    let code = status.split(' ').nth(1).unwrap_or("");
    let no_body = request.method == "HEAD" || code == "204" || code == "304";
    let html = !no_body
        && find("content-type").is_some_and(|v| v.starts_with("text/html"))
        && find("content-encoding").is_none_or(|v| v == "identity")
        && length.is_none_or(|n| n <= MAX_HTML);

    let mut page = Vec::new();
    if html {
        if chunked {
            copy_chunked(&mut answer, &mut page, false, MAX_HTML)?;
        } else {
            io::copy(
                &mut (&mut answer).take(length.unwrap_or(MAX_HTML)),
                &mut page,
            )?;
        }
        // One character per byte, so that the page keeps whatever encoding it has
        let text: String = page.iter().map(|b| *b as char).collect();
        page = latin1(&strip_tracker_scripts(&text, &engine.blocked_domains));
    }
    let mut out = format!("{status}\r\n");
    for (name, value) in &headers {
        let low = name.to_ascii_lowercase();
        if matches!(
            low.as_str(),
            "connection" | "keep-alive" | "proxy-connection"
        ) || (html
            && matches!(
                low.as_str(),
                "content-length" | "transfer-encoding" | "trailer"
            ))
        {
            continue;
        }
        out.push_str(&format!("{name}: {value}\r\n"));
    }
    if html {
        out.push_str(&format!("Content-Length: {}\r\n", page.len()));
    }
    out.push_str("Connection: close\r\n\r\n");
    client.write_all(&latin1(&out))?;
    if html {
        client.write_all(&page)
    } else if no_body {
        Ok(())
    } else {
        io::copy(&mut answer, client).map(|_| ())
    }
}

// --- control API ------------------------------------------------------------

#[derive(Deserialize)]
struct TorChange {
    on: bool,
}

#[derive(Deserialize)]
struct ParentalChange {
    pin: String,
    /// Sent to change the PIN.
    new_pin: Option<String>,
    #[serde(default)]
    remove: bool,
    #[serde(default = "family")]
    level: String,
    quiet_hour_start: Option<u8>,
    quiet_hour_end: Option<u8>,
    daily_limit_minutes: Option<u32>,
    #[serde(default)]
    extra_blocked_domains: Vec<String>,
}
fn family() -> String {
    "family".into()
}

fn status(proxy: &Proxy) -> serde_json::Value {
    let settings = proxy.snapshot();
    let hour = chrono::Local::now().hour() as u8;
    serde_json::json!({
        "tor": settings.tor,
        "tor_ready": proxy.tor_ready(),
        "blocked_domains": proxy.engine.blocked_domains.len() + proxy.engine.listed.len(),
        "parental": settings.parental.as_ref().map(|p| serde_json::json!({
            "level": p.level, "quiet_hour_start": p.quiet_hour_start, "quiet_hour_end": p.quiet_hour_end,
            "quiet_now": p.is_quiet_hour(hour), "daily_limit_minutes": p.daily_limit_minutes,
            "extra_blocked_domains": p.extra_blocked_domains,
        })),
    })
}

fn change_parental(proxy: &Proxy, change: ParentalChange) -> Result<(), (&'static str, String)> {
    let mut settings = proxy.settings.lock().unwrap_or_else(|e| e.into_inner());
    if settings
        .parental
        .as_ref()
        .is_some_and(|p| !p.verify_pin(&change.pin))
    {
        thread::sleep(Duration::from_secs(1)); // holding the lock: one guess a second
        return Err(("403 Forbidden", "Wrong PIN".into()));
    }
    let mut next = settings.clone();
    next.parental = if change.remove {
        None
    } else {
        let invalid = |e: String| ("400 Bad Request", e);
        if [change.quiet_hour_start, change.quiet_hour_end]
            .iter()
            .flatten()
            .any(|h| *h > 23)
        {
            return Err(invalid("Hours go from 0 to 23".into()));
        }
        let mut policy = ParentalPolicy::create(
            change.new_pin.as_deref().unwrap_or(&change.pin),
            &change.level,
        )
        .map_err(invalid)?;
        policy.quiet_hour_start = change.quiet_hour_start;
        policy.quiet_hour_end = change.quiet_hour_end;
        policy.daily_limit_minutes = change.daily_limit_minutes.filter(|m| *m > 0);
        policy.extra_blocked_domains = change
            .extra_blocked_domains
            .iter()
            .map(|d| d.trim().to_lowercase())
            .filter(|d| !d.is_empty())
            .collect();
        Some(policy)
    };
    proxy
        .save(&next)
        .map_err(|e| ("500 Internal Server Error", e))?;
    *settings = next;
    Ok(())
}

fn control(
    client: &mut TcpStream,
    reader: &mut BufReader<TcpStream>,
    request: &Request,
    proxy: &Proxy,
) {
    let json = "application/json";
    let error = |client: &mut TcpStream, code: &str, text: &str| {
        respond(
            client,
            code,
            json,
            serde_json::json!({ "error": text }).to_string().as_bytes(),
            "",
        );
    };
    let host = request.header("host").unwrap_or("").to_ascii_lowercase();
    let host = host
        .rsplit_once(':')
        .map_or(host.as_str(), |(name, _)| name);
    if host != "127.0.0.1" && host != "localhost" {
        return error(client, "403 Forbidden", "host not allowed");
    }
    // Web pages may not read or change anything here; the extension and the desktop may
    let mut cors = String::new();
    match request.header("origin") {
        Some(origin)
            if [
                "http://127.0.0.1:3000",
                "http://localhost:3000",
                "tauri://localhost",
            ]
            .contains(&origin)
                || proxy.origins.iter().any(|o| o == origin) =>
        {
            cors = format!("Access-Control-Allow-Origin: {origin}\r\nAccess-Control-Allow-Headers: content-type\r\nVary: Origin\r\n");
        }
        Some(_) => return error(client, "403 Forbidden", "origin not allowed"),
        None if request
            .header("sec-fetch-site")
            .is_some_and(|v| v == "cross-site") =>
        {
            return error(client, "403 Forbidden", "origin not allowed")
        }
        None => {}
    }
    if request.method == "OPTIONS" {
        return respond(client, "204 No Content", json, b"", &cors);
    }
    let length: u64 = request
        .header("content-length")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    if length > 64 * 1024 {
        return error(client, "413 Content Too Large", "too large");
    }
    let mut body = Vec::new();
    let _ = reader.take(length).read_to_end(&mut body);

    let (path, query) = request
        .target
        .split_once('?')
        .unwrap_or((&request.target, ""));
    let result: Result<serde_json::Value, (&str, String)> = match (request.method.as_str(), path) {
        ("GET", "/safa/status") => Ok(status(proxy)),
        ("GET", "/safa/inspect") => {
            let url = url::form_urlencoded::parse(query.as_bytes())
                .find(|(k, _)| k == "url")
                .map(|(_, v)| v.into_owned())
                .unwrap_or_default();
            Ok(match proxy.check(&url) {
                Ok(()) => serde_json::json!({ "allowed": true }),
                Err((category, reason)) => {
                    serde_json::json!({ "allowed": false, "category": category, "reason": reason })
                }
            })
        }
        ("POST", "/safa/tor") => serde_json::from_slice::<TorChange>(&body)
            .map_err(|e| ("400 Bad Request", e.to_string()))
            .and_then(|change| {
                if change.on && !proxy.start_tor() {
                    return Err((
                        "503 Service Unavailable",
                        "The Tor service is not running on this computer".into(),
                    ));
                }
                let mut settings = proxy.settings.lock().unwrap_or_else(|e| e.into_inner());
                let next = Settings {
                    tor: change.on,
                    ..settings.clone()
                };
                proxy
                    .save(&next)
                    .map_err(|e| ("500 Internal Server Error", e))?;
                *settings = next;
                drop(settings);
                if !change.on && proxy.tor_address == TOR {
                    Proxy::systemctl("stop");
                }
                Ok(status(proxy))
            }),
        ("POST", "/safa/parental") => serde_json::from_slice::<ParentalChange>(&body)
            .map_err(|e| ("400 Bad Request", e.to_string()))
            .and_then(|change| change_parental(proxy, change))
            .map(|_| status(proxy)),
        // Lets the screen-time limit be lifted for today by whoever knows the PIN
        ("POST", "/safa/pin") => {
            let pin = serde_json::from_slice::<serde_json::Value>(&body)
                .ok()
                .and_then(|v| v["pin"].as_str().map(str::to_string))
                .unwrap_or_default();
            let settings = proxy.settings.lock().unwrap_or_else(|e| e.into_inner());
            if settings
                .parental
                .as_ref()
                .is_some_and(|p| p.verify_pin(&pin))
            {
                Ok(serde_json::json!({ "ok": true }))
            } else {
                thread::sleep(Duration::from_secs(1));
                Err(("403 Forbidden", "Wrong PIN".into()))
            }
        }
        _ => Err(("404 Not Found", "unknown request".into())),
    };
    match result {
        Ok(value) => respond(client, "200 OK", json, value.to_string().as_bytes(), &cors),
        Err((code, text)) => respond(
            client,
            code,
            json,
            serde_json::json!({ "error": text }).to_string().as_bytes(),
            &cors,
        ),
    }
}

pub fn run_proxy(listen: &str, proxy: Proxy) -> Result<(), String> {
    let listener = TcpListener::bind(listen).map_err(|e| e.to_string())?;
    println!("[safa-browser] filtering proxy on http://{listen}");
    let proxy = Arc::new(proxy);
    if proxy.snapshot().tor {
        let proxy = proxy.clone();
        thread::spawn(move || proxy.start_tor());
    }
    for stream in listener.incoming().flatten() {
        let proxy = proxy.clone();
        thread::spawn(move || handle_proxy_client(stream, &proxy));
    }
    Ok(())
}

// --- parental policy --------------------------------------------------------

/// Sites a "strict" policy refuses besides the faith-safety rules.
const STRICT_SITES: [&str; 14] = [
    "tiktok.com",
    "instagram.com",
    "facebook.com",
    "snapchat.com",
    "x.com",
    "twitter.com",
    "reddit.com",
    "twitch.tv",
    "discord.com",
    "omegle.com",
    "tinder.com",
    "badoo.com",
    "roblox.com",
    "pinterest.com",
];

pub fn hash_pin(pin: &str) -> (String, String) {
    let mut salt = [0u8; 16];
    rand::thread_rng().fill_bytes(&mut salt);
    (
        hex_encode(&salt),
        hex_encode(&pbkdf2_key(pin.as_bytes(), &salt, 50_000)),
    )
}

pub fn pin_matches(pin: &str, salt: &str, hash: &str) -> bool {
    let (Ok(salt), Ok(hash)) = (hex_decode(salt), hex_decode(hash)) else {
        return false;
    };
    let given = pbkdf2_key(pin.as_bytes(), &salt, 50_000);
    given.len() == hash.len() && given.iter().zip(&hash).fold(0, |d, (a, b)| d | (a ^ b)) == 0
}

impl ParentalPolicy {
    pub fn check(&self, url: &str, hour: u8) -> Result<(), (String, String)> {
        if self.is_quiet_hour(hour) {
            return Err((
                "Quiet hours".into(),
                format!(
                    "The internet rests until {}:00",
                    self.quiet_hour_end.unwrap_or(0)
                ),
            ));
        }
        let host = Url::parse(url)
            .ok()
            .and_then(|u| u.host_str().map(str::to_string))
            .unwrap_or_default();
        let matches = |domain: &str| SafaBrowserEngine::host_matches(&host, domain);
        if self.extra_blocked_domains.iter().any(|d| matches(d)) {
            return Err((
                "Parental controls".into(),
                "A parent blocked this site".into(),
            ));
        }
        if self.level == "strict" && STRICT_SITES.iter().any(|d| matches(d)) {
            return Err((
                "Parental controls".into(),
                "Social media is off at the strict level".into(),
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn start(path: Option<PathBuf>, tor: &str) -> (std::net::SocketAddr, Arc<Proxy>) {
        let proxy = Arc::new(Proxy::new(SafaBrowserEngine::new(), path, tor).unwrap());
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let shared = proxy.clone();
        thread::spawn(move || {
            for client in listener.incoming().flatten() {
                let shared = shared.clone();
                thread::spawn(move || handle_proxy_client(client, &shared));
            }
        });
        (address, proxy)
    }

    /// A web server that answers with `reply` and hands over what it received.
    fn origin(
        reply: Vec<u8>,
        until: &'static [u8],
    ) -> (std::net::SocketAddr, thread::JoinHandle<Vec<u8>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let handle = thread::spawn(move || {
            let (mut s, _) = listener.accept().unwrap();
            s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
            let (mut got, mut part) = (Vec::new(), [0u8; 4096]);
            while !got.windows(until.len()).any(|w| w == until) {
                match s.read(&mut part) {
                    Ok(n) if n > 0 => got.extend_from_slice(&part[..n]),
                    _ => break,
                }
            }
            s.write_all(&reply).unwrap();
            got
        });
        (address, handle)
    }

    fn ask(address: std::net::SocketAddr, request: &str) -> Vec<u8> {
        let mut s = TcpStream::connect(address).unwrap();
        s.write_all(request.as_bytes()).unwrap();
        let mut out = Vec::new();
        s.read_to_end(&mut out).unwrap();
        out
    }
    fn api(
        address: std::net::SocketAddr,
        method: &str,
        path: &str,
        headers: &str,
        body: &str,
    ) -> String {
        String::from_utf8(ask(address, &format!("{method} {path} HTTP/1.1\r\nHost: {address}\r\n{headers}Content-Length: {}\r\n\r\n{body}", body.len()))).unwrap()
    }

    #[test]
    fn a_posted_form_reaches_the_site() {
        let (site, got) = origin(
            b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok".to_vec(),
            b"salaam",
        );
        let (proxy, _) = start(None, "127.0.0.1:1");
        let reply = ask(proxy, &format!("POST http://{site}/form?x=1 HTTP/1.1\r\nHost: {site}\r\nAccept-Encoding: gzip\r\nContent-Length: 11\r\n\r\nname=salaam"));
        assert!(reply.ends_with(b"ok"));
        let got = String::from_utf8(got.join().unwrap()).unwrap();
        assert!(
            got.starts_with("POST /form?x=1 HTTP/1.1\r\n") && got.ends_with("\r\n\r\nname=salaam"),
            "{got}"
        );
        assert!(!got.contains("gzip"));
    }

    #[test]
    fn chunked_pages_in_an_old_arabic_encoding_survive_the_tracker_filter() {
        let salaam = [0xd3u8, 0xe1, 0xc7, 0xe3]; // windows-1256
        let mut reply = b"HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=windows-1256\r\nTransfer-Encoding: chunked\r\n\r\n4\r\n".to_vec();
        reply.extend_from_slice(&salaam);
        reply.extend_from_slice(
            b"\r\n3b\r\n<script src=\"https://www.doubleclick.net/tag.js\"></script>!\r\n0\r\n\r\n",
        );
        let (site, _got) = origin(reply, b"\r\n\r\n");
        let (proxy, _) = start(None, "127.0.0.1:1");
        let page = ask(
            proxy,
            &format!("GET http://{site}/ HTTP/1.1\r\nHost: {site}\r\n\r\n"),
        );
        let body = &page[page.windows(4).position(|w| w == b"\r\n\r\n").unwrap() + 4..];
        assert!(
            body.starts_with(&salaam) && body.ends_with(b"!"),
            "{}",
            String::from_utf8_lossy(body)
        );
        let text = String::from_utf8_lossy(&page);
        assert!(!text.contains("doubleclick") && !text.contains("chunked"));
    }

    #[test]
    fn with_tor_on_every_name_goes_to_tor_and_never_around_it() {
        let tor = TcpListener::bind("127.0.0.1:0").unwrap();
        let tor_address = tor.local_addr().unwrap().to_string();
        let asked = thread::spawn(move || {
            for stream in tor.incoming() {
                let mut s = stream.unwrap();
                let mut hello = [0u8; 3];
                if s.read_exact(&mut hello).is_err() {
                    continue; // only checked whether the service runs
                }
                s.write_all(&[5, 0]).unwrap();
                let mut head = [0u8; 5];
                s.read_exact(&mut head).unwrap();
                let mut name = vec![0u8; head[4] as usize + 2];
                s.read_exact(&mut name).unwrap();
                s.write_all(&[5, 0, 0, 1, 0, 0, 0, 0, 0, 0]).unwrap();
                let mut request = [0u8; 1024];
                let _ = s.read(&mut request);
                s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 3\r\n\r\ntor")
                    .unwrap();
                name.truncate(name.len() - 2);
                return String::from_utf8(name).unwrap();
            }
            unreachable!()
        });
        let (proxy, shared) = start(None, &tor_address);
        assert!(api(proxy, "POST", "/safa/tor", "", "{\"on\":true}").contains("\"tor\":true"));
        assert!(ask(
            proxy,
            "GET http://example.invalid/ HTTP/1.1\r\nHost: example.invalid\r\n\r\n"
        )
        .ends_with(b"tor"));
        assert_eq!(asked.join().unwrap(), "example.invalid");
        // The service has stopped: refuse, do not go direct
        let (site, _got) = origin(b"HTTP/1.1 200 OK\r\n\r\ndirect".to_vec(), b"\r\n\r\n");
        let reply = String::from_utf8(ask(
            proxy,
            &format!("GET http://{site}/ HTTP/1.1\r\nHost: {site}\r\n\r\n"),
        ))
        .unwrap();
        assert!(reply.starts_with("HTTP/1.1 502"), "{reply}");
        assert!(shared.snapshot().tor);
    }

    #[test]
    fn parental_settings_need_the_pin_and_survive_a_restart() {
        let path = std::env::temp_dir().join(format!("safa-settings-{}.json", std::process::id()));
        let _ = fs::remove_file(&path);
        let (proxy, _) = start(Some(path.clone()), "127.0.0.1:1");
        let set = |pin: &str, rest: &str| {
            api(
                proxy,
                "POST",
                "/safa/parental",
                "",
                &format!("{{\"pin\":\"{pin}\"{rest}}}"),
            )
        };
        assert!(set("4829", ",\"level\":\"strict\",\"daily_limit_minutes\":60,\"extra_blocked_domains\":[\"Games.example\"]").starts_with("HTTP/1.1 200"));
        assert!(set("0000", ",\"remove\":true").starts_with("HTTP/1.1 403"));
        let inspect = |url: &str| api(proxy, "GET", &format!("/safa/inspect?url={url}"), "", "");
        assert!(inspect("https://www.games.example/").contains("\"allowed\":false"));
        assert!(inspect("https://m.facebook.com/").contains("\"allowed\":false"));
        assert!(inspect("https://quran.com/").contains("\"allowed\":true"));
        let status = api(proxy, "GET", "/safa/status", "", "");
        assert!(status.contains("\"daily_limit_minutes\":60") && !status.contains("pin_hash"));
        let (again, _) = start(Some(path.clone()), "127.0.0.1:1");
        assert!(api(
            again,
            "GET",
            "/safa/inspect?url=https://games.example/",
            "",
            ""
        )
        .contains("\"allowed\":false"));
        assert!(set("4829", ",\"remove\":true").contains("\"parental\":null"));
        fs::remove_file(&path).unwrap();
    }

    #[test]
    fn web_pages_cannot_use_the_control_api() {
        let (proxy, _) = start(None, "127.0.0.1:1");
        assert!(api(
            proxy,
            "GET",
            "/safa/status",
            "Origin: https://evil.example\r\n",
            ""
        )
        .starts_with("HTTP/1.1 403"));
        assert!(ask(
            proxy,
            "GET /safa/status HTTP/1.1\r\nHost: evil.example:8888\r\n\r\n"
        )
        .starts_with(b"HTTP/1.1 403"));
        assert!(api(
            proxy,
            "GET",
            "/safa/status",
            "Origin: http://127.0.0.1:3000\r\n",
            ""
        )
        .contains("Access-Control-Allow-Origin: http://127.0.0.1:3000"));
        assert!(api(proxy, "POST", "/safa/tor", "", "{\"on\":true}").starts_with("HTTP/1.1 503"));
    }

    #[test]
    fn the_blocked_page_shows_the_address_as_text() {
        let (proxy, _) = start(None, "127.0.0.1:1");
        let page = String::from_utf8(ask(
            proxy,
            "GET http://casino.example/<img/src=x> HTTP/1.1\r\nHost: casino.example\r\n\r\n",
        ))
        .unwrap();
        assert!(
            page.starts_with("HTTP/1.1 403") && !page.contains("<img"),
            "{page}"
        );
    }
}
