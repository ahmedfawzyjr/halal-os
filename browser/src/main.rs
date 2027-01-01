//! Safa Sovereign Web Filter & Local HTTP Filtering Proxy (safa-browser)
//! Features:
//!   - Exact domain/subdomain matching & token-boundary faith-safety rules
//!   - Custom JSON allowlist/blocklist & JSONL audit log
//!   - RFC 1035 DNS wire-format query builder & A-record parser (for DoH)
//!   - PIN-locked Parental Controls with quiet hours & strictness tiers
//!   - HTML tracker <script> sanitizer inside live loopback HTTP filtering proxy
//!   - Persistent bookmarks store

use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Nonce};
use hmac::{Hmac, Mac};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

type HmacSha256 = Hmac<Sha256>;

fn hex_decode(s: &str) -> Result<Vec<u8>, String> {
    let t = s.trim();
    if !t.len().is_multiple_of(2) {
        return Err("invalid hex length".into());
    }
    (0..t.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&t[i..i + 2], 16).map_err(|e| e.to_string()))
        .collect()
}

fn pbkdf2_key(password: &[u8], salt: &[u8], iters: u32) -> [u8; 32] {
    let mut mac = <HmacSha256 as Mac>::new_from_slice(password).expect("HMAC");
    mac.update(salt);
    mac.update(&1u32.to_be_bytes());
    let mut u = mac.finalize().into_bytes();
    let mut t = u;
    for _ in 1..iters {
        let mut m = <HmacSha256 as Mac>::new_from_slice(password).expect("HMAC");
        m.update(&u);
        u = m.finalize().into_bytes();
        for (ti, ui) in t.iter_mut().zip(u.iter()) {
            *ti ^= *ui;
        }
    }
    let mut out = [0u8; 32];
    out.copy_from_slice(&t);
    out
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VaultCredential {
    pub origin: String,
    pub username: String,
    pub password: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct EncryptedVaultFile {
    salt_hex: String,
    nonce_hex: String,
    ciphertext_hex: String,
    iterations: u32,
}

pub fn load_password_vault(
    path: &std::path::Path,
    master: &str,
) -> Result<Vec<VaultCredential>, String> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let raw = fs::read_to_string(path).map_err(|e| e.to_string())?;
    let ef: EncryptedVaultFile = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
    let salt = hex_decode(&ef.salt_hex)?;
    let nonce = hex_decode(&ef.nonce_hex)?;
    let ct = hex_decode(&ef.ciphertext_hex)?;
    let key = pbkdf2_key(master.as_bytes(), &salt, ef.iterations);
    let cipher = Aes256Gcm::new_from_slice(&key).map_err(|e| e.to_string())?;
    let pt = cipher
        .decrypt(Nonce::from_slice(&nonce), ct.as_slice())
        .map_err(|_| "Invalid master password or tampered vault".to_string())?;
    serde_json::from_slice(&pt).map_err(|e| e.to_string())
}

pub fn save_password_vault(
    path: &std::path::Path,
    master: &str,
    creds: &[VaultCredential],
) -> Result<(), String> {
    if master.len() < 6 {
        return Err("Master password must be at least 6 characters".into());
    }
    let mut salt = [0u8; 16];
    let mut nonce = [0u8; 12];
    rand::thread_rng().fill_bytes(&mut salt);
    rand::thread_rng().fill_bytes(&mut nonce);
    let iters = 50_000u32;
    let key = pbkdf2_key(master.as_bytes(), &salt, iters);
    let cipher = Aes256Gcm::new_from_slice(&key).map_err(|e| e.to_string())?;
    let pt = serde_json::to_vec(creds).map_err(|e| e.to_string())?;
    let ct = cipher
        .encrypt(Nonce::from_slice(&nonce), pt.as_slice())
        .map_err(|e| e.to_string())?;
    let ef = EncryptedVaultFile {
        salt_hex: hex_encode(&salt),
        nonce_hex: hex_encode(&nonce),
        ciphertext_hex: hex_encode(&ct),
        iterations: iters,
    };
    fs::write(path, serde_json::to_string_pretty(&ef).unwrap()).map_err(|e| e.to_string())
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct ScreenTimeStore {
    pub domains_seconds: std::collections::BTreeMap<String, u64>,
}

impl ScreenTimeStore {
    pub fn load(path: &std::path::Path) -> Self {
        fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &std::path::Path) -> Result<(), String> {
        fs::write(path, serde_json::to_string_pretty(self).unwrap()).map_err(|e| e.to_string())
    }

    pub fn log_time(&mut self, domain: &str, secs: u64) {
        *self
            .domains_seconds
            .entry(domain.to_ascii_lowercase())
            .or_insert(0) += secs;
    }

    pub fn total_seconds(&self) -> u64 {
        self.domains_seconds.values().sum()
    }
}

/// Extract clean readable article text by stripping script/style/nav/aside/footer blocks and HTML tags.
pub fn extract_reader_mode(html: &str) -> String {
    let mut work = html.to_string();
    for tag in ["script", "style", "nav", "aside", "footer"] {
        loop {
            let low = work.to_ascii_lowercase();
            let open = format!("<{}", tag);
            let close = format!("</{}>", tag);
            if let Some(s) = low.find(&open) {
                if let Some(e_rel) = low[s..].find(&close) {
                    work.replace_range(s..s + e_rel + close.len(), " ");
                    continue;
                }
            }
            break;
        }
    }
    let mut out = String::with_capacity(work.len());
    let mut in_tag = false;
    for ch in work.chars() {
        match ch {
            '<' => {
                in_tag = true;
                out.push(' ');
            }
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}
use std::collections::HashSet;
use std::env;
use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use url::Url;

fn hex_encode(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{:02x}", b)).collect()
}

fn sha256_salted(salt: &str, secret: &str) -> String {
    let mut h = Sha256::new();
    h.update(salt.as_bytes());
    h.update(b":");
    h.update(secret.as_bytes());
    hex_encode(&h.finalize())
}

/// Build an RFC 1035 DNS query packet (Type A, Class IN) suitable for DoH POST application/dns-message.
pub fn build_dns_query(domain: &str, tx_id: u16) -> Result<Vec<u8>, String> {
    let clean = domain.trim().trim_end_matches('.');
    if clean.is_empty() || clean.len() > 253 {
        return Err("Invalid domain name length".into());
    }
    let mut pkt = Vec::with_capacity(18 + clean.len());
    pkt.extend_from_slice(&tx_id.to_be_bytes());
    pkt.extend_from_slice(&[0x01, 0x00]); // Recursion Desired
    pkt.extend_from_slice(&[0x00, 0x01]); // QDCOUNT = 1
    pkt.extend_from_slice(&[0x00, 0x00, 0x00, 0x00, 0x00, 0x00]);
    for label in clean.split('.') {
        if label.is_empty() || label.len() > 63 {
            return Err(format!("Invalid DNS label '{}'", label));
        }
        pkt.push(label.len() as u8);
        pkt.extend_from_slice(label.as_bytes());
    }
    pkt.push(0x00); // root terminator
    pkt.extend_from_slice(&[0x00, 0x01]); // QTYPE = A
    pkt.extend_from_slice(&[0x00, 0x01]); // QCLASS = IN
    Ok(pkt)
}

/// Parse IPv4 A records from an RFC 1035 DNS wire response.
pub fn parse_dns_response_a(packet: &[u8]) -> Result<Vec<Ipv4Addr>, String> {
    if packet.len() < 12 {
        return Err("DNS packet too short".into());
    }
    let qdcount = u16::from_be_bytes([packet[4], packet[5]]) as usize;
    let ancount = u16::from_be_bytes([packet[6], packet[7]]) as usize;
    let mut off = 12;

    for _ in 0..qdcount {
        while off < packet.len() {
            let len = packet[off] as usize;
            if len == 0 {
                off += 1;
                break;
            }
            if len & 0xC0 == 0xC0 {
                off += 2;
                break;
            }
            off += 1 + len;
        }
        off += 4; // QTYPE + QCLASS
    }

    let mut addrs = Vec::new();
    for _ in 0..ancount {
        if off >= packet.len() {
            break;
        }
        if packet[off] & 0xC0 == 0xC0 {
            off += 2;
        } else {
            while off < packet.len() && packet[off] != 0 {
                off += 1 + packet[off] as usize;
            }
            off += 1;
        }
        if off + 10 > packet.len() {
            break;
        }
        let rtype = u16::from_be_bytes([packet[off], packet[off + 1]]);
        let rdlen = u16::from_be_bytes([packet[off + 8], packet[off + 9]]) as usize;
        off += 10;
        if off + rdlen > packet.len() {
            break;
        }
        if rtype == 1 && rdlen == 4 {
            addrs.push(Ipv4Addr::new(
                packet[off],
                packet[off + 1],
                packet[off + 2],
                packet[off + 3],
            ));
        }
        off += rdlen;
    }
    Ok(addrs)
}

/// Remove `<script ...src="...blocked_domain...">...</script>` tags from HTML responses.
pub fn strip_tracker_scripts(html: &str, blocked_domains: &HashSet<String>) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    let lower = html.to_ascii_lowercase();
    let mut pos = 0;
    while let Some(rel_start) = lower[pos..].find("<script") {
        let start = pos + rel_start;
        out.push_str(&html[pos..start]);
        let end_tag = if let Some(rel_end) = lower[start..].find("</script>") {
            start + rel_end + "</script>".len()
        } else {
            html.len()
        };
        let snippet = &lower[start..end_tag];
        let is_tracker = blocked_domains.iter().any(|d| snippet.contains(d.as_str()));
        if is_tracker {
            out.push_str("<!-- safa-browser: tracker script stripped -->");
        } else {
            out.push_str(&html[start..end_tag]);
        }
        pos = end_tag;
        rest = &html[pos..];
    }
    out.push_str(rest);
    out
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParentalPolicy {
    pub level: String, // strict | family | moderate
    pub pin_salt: String,
    pub pin_hash: String,
    pub quiet_hour_start: Option<u8>,
    pub quiet_hour_end: Option<u8>,
    #[serde(default)]
    pub extra_blocked_domains: Vec<String>,
}

impl ParentalPolicy {
    pub fn create(pin: &str, level: &str) -> Result<Self, String> {
        if pin.len() < 4 {
            return Err("Parental PIN must be at least 4 characters".into());
        }
        let salt = format!(
            "{:x}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(1)
        );
        let pin_hash = sha256_salted(&salt, pin);
        Ok(Self {
            level: level.to_lowercase(),
            pin_salt: salt,
            pin_hash,
            quiet_hour_start: None,
            quiet_hour_end: None,
            extra_blocked_domains: Vec::new(),
        })
    }

    pub fn verify_pin(&self, pin: &str) -> bool {
        sha256_salted(&self.pin_salt, pin) == self.pin_hash
    }

    pub fn is_quiet_hour(&self, hour_utc: u8) -> bool {
        if let (Some(start), Some(end)) = (self.quiet_hour_start, self.quiet_hour_end) {
            if start <= end {
                hour_utc >= start && hour_utc < end
            } else {
                hour_utc >= start || hour_utc < end
            }
        } else {
            false
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Bookmark {
    pub title: String,
    pub url: String,
    pub added_unix: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FilterRule {
    pub category: String,
    pub pattern: String,
    pub reason: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct CustomRulesFile {
    #[serde(default)]
    pub allow_domains: Vec<String>,
    #[serde(default)]
    pub block_domains: Vec<String>,
    #[serde(default)]
    pub keyword_rules: Vec<FilterRule>,
}

#[derive(Debug, Clone, Serialize)]
pub struct InspectionDecision {
    pub url: String,
    pub allowed: bool,
    pub category: Option<String>,
    pub reason: Option<String>,
    pub timestamp_unix: u64,
}

const MAX_AUDIT_LOG_BYTES: u64 = 1_000_000;

#[derive(Clone)]
pub struct SafaBrowserEngine {
    pub doh_primary: &'static str,
    pub doh_secondary: &'static str,
    pub filter_rules: Vec<FilterRule>,
    pub blocked_domains: HashSet<String>,
    pub allowed_domains: HashSet<String>,
    pub audit_log_path: Option<PathBuf>,
}

impl SafaBrowserEngine {
    pub fn new() -> Self {
        let blocked_domains = [
            "doubleclick.net",
            "google-analytics.com",
            "ads.facebook.com",
            "popads.net",
            "scorecardresearch.com",
            "taboola.com",
            "outbrain.com",
            "telemetry.microsoft.com",
            "analytics.tiktok.com",
            "adservice.google.com",
            "crashlytics.com",
        ]
        .iter()
        .map(|s| (*s).to_string())
        .collect();

        let filter_rules = vec![
            FilterRule {
                category: "Gambling/Maysir".into(),
                pattern: "casino".into(),
                reason: "Maysir (gambling/betting) violates Islamic ethics".into(),
            },
            FilterRule {
                category: "Gambling/Maysir".into(),
                pattern: "betting".into(),
                reason: "Maysir (gambling/betting) violates Islamic ethics".into(),
            },
            FilterRule {
                category: "Gambling/Maysir".into(),
                pattern: "poker".into(),
                reason: "Maysir (gambling/betting) violates Islamic ethics".into(),
            },
            FilterRule {
                category: "Gambling/Maysir".into(),
                pattern: "slot-machine".into(),
                reason: "Maysir (gambling/betting) violates Islamic ethics".into(),
            },
            FilterRule {
                category: "Pornography/Fahisha".into(),
                pattern: "porn".into(),
                reason: "Explicit content / Fahisha violates Islamic ethics".into(),
            },
            FilterRule {
                category: "Pornography/Fahisha".into(),
                pattern: "xxx".into(),
                reason: "Explicit content / Fahisha violates Islamic ethics".into(),
            },
            FilterRule {
                category: "Pornography/Fahisha".into(),
                pattern: "nudity".into(),
                reason: "Explicit content / Fahisha violates Islamic ethics".into(),
            },
            FilterRule {
                category: "Usury/Riba".into(),
                pattern: "payday-loan".into(),
                reason: "Predatory usury / Riba violates Islamic ethics".into(),
            },
            FilterRule {
                category: "Usury/Riba".into(),
                pattern: "binary-options".into(),
                reason: "Gharar and deceptive trading schemes".into(),
            },
            FilterRule {
                category: "Intoxicants/Khamr".into(),
                pattern: "online-liquor".into(),
                reason: "Intoxicants / Khamr promotion violates Islamic ethics".into(),
            },
        ];

        Self {
            doh_primary: "https://family.cloudflare-dns.com/dns-query",
            doh_secondary: "https://dns-family.adguard.com/dns-query",
            filter_rules,
            blocked_domains,
            allowed_domains: HashSet::new(),
            audit_log_path: None,
        }
    }

    pub fn load_custom_rules(&mut self, path: &str) -> Result<(), String> {
        let raw = fs::read_to_string(path).map_err(|e| format!("Failed reading rules: {}", e))?;
        let custom: CustomRulesFile =
            serde_json::from_str(&raw).map_err(|e| format!("Invalid rules JSON: {}", e))?;
        for d in custom.allow_domains {
            self.allowed_domains.insert(d.trim().to_lowercase());
        }
        for d in custom.block_domains {
            self.blocked_domains.insert(d.trim().to_lowercase());
        }
        for r in custom.keyword_rules {
            self.filter_rules.push(FilterRule {
                category: r.category,
                pattern: r.pattern.to_lowercase(),
                reason: r.reason,
            });
        }
        Ok(())
    }

    fn host_matches(host: &str, domain: &str) -> bool {
        let h = host.trim_end_matches('.').to_lowercase();
        let d = domain.trim_end_matches('.').to_lowercase();
        h == d || h.ends_with(&format!(".{}", d))
    }

    fn matches_boundary(haystack: &str, pattern: &str) -> bool {
        let h = haystack.to_lowercase();
        let p = pattern.to_lowercase();
        let mut start = 0;
        while let Some(idx) = h[start..].find(&p) {
            let abs = start + idx;
            let end = abs + p.len();
            let before_ok = abs == 0 || !h.as_bytes()[abs - 1].is_ascii_alphanumeric();
            let after_ok = end == h.len() || !h.as_bytes()[end].is_ascii_alphanumeric();
            if before_ok && after_ok {
                return true;
            }
            start = abs + 1;
        }
        false
    }

    pub fn inspect_url(&self, raw_url: &str) -> Result<bool, (String, String)> {
        let normalized = if raw_url.contains("://") {
            raw_url.to_string()
        } else {
            format!("http://{}", raw_url)
        };
        let parsed = Url::parse(&normalized)
            .map_err(|_| ("Invalid URL".into(), "URL could not be parsed".into()))?;
        let host = parsed.host_str().unwrap_or("").to_lowercase();

        for allowed in &self.allowed_domains {
            if Self::host_matches(&host, allowed) {
                return Ok(true);
            }
        }
        for blocked in &self.blocked_domains {
            if Self::host_matches(&host, blocked) {
                return Err((
                    "Telemetry/Ad Tracker".into(),
                    format!("Blocked domain matching {}", blocked),
                ));
            }
        }
        let target_parts = format!(
            "{} {} {}",
            host,
            parsed.path(),
            parsed.query().unwrap_or("")
        );
        for rule in &self.filter_rules {
            if Self::matches_boundary(&target_parts, &rule.pattern) {
                return Err((rule.category.clone(), rule.reason.clone()));
            }
        }
        Ok(true)
    }

    pub fn log_decision(&self, decision: &InspectionDecision) {
        if let Some(ref path) = self.audit_log_path {
            // Visited pages are nobody's business: keep only the host of refused ones
            if decision.allowed {
                return;
            }
            let mut entry = decision.clone();
            if let Some(host) = Url::parse(&entry.url)
                .ok()
                .and_then(|u| u.host_str().map(str::to_string))
            {
                entry.url = host;
            }
            if std::fs::metadata(path).is_ok_and(|m| m.len() > MAX_AUDIT_LOG_BYTES) {
                let _ = std::fs::rename(path, path.with_extension("old"));
            }
            if let Ok(line) = serde_json::to_string(&entry) {
                if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(path) {
                    let _ = writeln!(f, "{}", line);
                }
            }
        }
    }

    pub fn evaluate_and_log(&self, url: &str) -> InspectionDecision {
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let decision = match self.inspect_url(url) {
            Ok(_) => InspectionDecision {
                url: url.to_string(),
                allowed: true,
                category: None,
                reason: None,
                timestamp_unix: ts,
            },
            Err((cat, reason)) => InspectionDecision {
                url: url.to_string(),
                allowed: false,
                category: Some(cat),
                reason: Some(reason),
                timestamp_unix: ts,
            },
        };
        self.log_decision(&decision);
        decision
    }
}

impl Default for SafaBrowserEngine {
    fn default() -> Self {
        Self::new()
    }
}

fn send_forbidden(client: &mut TcpStream, url: &str, cat: &str, reason: &str) {
    let body = format!(
        "<!DOCTYPE html><html><head><meta charset='utf-8'><title>Blocked by Safa</title></head>\
        <body><h1>403 Forbidden - Blocked by Safa Filter</h1><p>URL: {}</p><p>Category: {}</p><p>Reason: {}</p></body></html>",
        url, cat, reason
    );
    let resp = format!(
        "HTTP/1.1 403 Forbidden\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        body.len(),
        body
    );
    let _ = client.write_all(resp.as_bytes());
}

fn handle_proxy_client(mut client: TcpStream, engine: SafaBrowserEngine) {
    let _ = client.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = client.set_write_timeout(Some(Duration::from_secs(5)));
    let mut reader = match client.try_clone() {
        Ok(c) => BufReader::new(c),
        Err(_) => return,
    };
    let mut request_line = String::new();
    if reader.read_line(&mut request_line).unwrap_or(0) == 0 {
        return;
    }
    let parts: Vec<&str> = request_line.split_whitespace().collect();
    if parts.len() < 3 {
        return;
    }
    let (method, target, version) = (parts[0], parts[1], parts[2]);
    let mut headers = Vec::new();
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" || line == "\n" {
            break;
        }
        headers.push(line);
    }

    let inspect_target = if method.eq_ignore_ascii_case("CONNECT") {
        format!("https://{}", target)
    } else {
        target.to_string()
    };
    let decision = engine.evaluate_and_log(&inspect_target);
    if !decision.allowed {
        send_forbidden(
            &mut client,
            &inspect_target,
            decision.category.as_deref().unwrap_or("Blocked"),
            decision.reason.as_deref().unwrap_or("Policy violation"),
        );
        return;
    }

    if method.eq_ignore_ascii_case("CONNECT") {
        match TcpStream::connect(target) {
            Ok(mut upstream) => {
                let _ = client.write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n");
                let (mut uc, mut cc) = match (upstream.try_clone(), client.try_clone()) {
                    (Ok(u), Ok(c)) => (u, c),
                    _ => return,
                };
                let t1 = thread::spawn(move || {
                    let _ = std::io::copy(&mut cc, &mut uc);
                });
                let _ = std::io::copy(&mut upstream, &mut client);
                let _ = t1.join();
            }
            Err(_) => {
                let _ = client.write_all(b"HTTP/1.1 502 Bad Gateway\r\nConnection: close\r\n\r\n");
            }
        }
        return;
    }

    let parsed = match Url::parse(target) {
        Ok(u) => u,
        Err(_) => {
            let _ = client.write_all(b"HTTP/1.1 400 Bad Request\r\nConnection: close\r\n\r\n");
            return;
        }
    };
    let host = match parsed.host_str() {
        Some(h) => h,
        None => {
            let _ = client.write_all(b"HTTP/1.1 400 Bad Request\r\nConnection: close\r\n\r\n");
            return;
        }
    };
    let addr = format!("{}:{}", host, parsed.port_or_known_default().unwrap_or(80));
    let path_q = match parsed.query() {
        Some(q) => format!("{}?{}", parsed.path(), q),
        None => parsed.path().to_string(),
    };
    let mut upstream = match TcpStream::connect(&addr) {
        Ok(s) => s,
        Err(_) => {
            let _ = client.write_all(b"HTTP/1.1 502 Bad Gateway\r\nConnection: close\r\n\r\n");
            return;
        }
    };
    let _ = upstream.set_read_timeout(Some(Duration::from_secs(5)));

    let mut out = format!("{} {} {}\r\n", method, path_q, version);
    for h in headers {
        let low = h.to_ascii_lowercase();
        if low.starts_with("proxy-connection:") || low.starts_with("connection:") {
            continue;
        }
        out.push_str(&h);
    }
    out.push_str("Connection: close\r\n\r\n");
    if upstream.write_all(out.as_bytes()).is_err() {
        return;
    }

    let mut raw_resp = Vec::new();
    let _ = upstream.read_to_end(&mut raw_resp);
    if let Some(split) = raw_resp.windows(4).position(|w| w == b"\r\n\r\n") {
        let head = String::from_utf8_lossy(&raw_resp[..split]);
        let body = &raw_resp[split + 4..];
        if head
            .to_ascii_lowercase()
            .contains("content-type: text/html")
        {
            let cleaned =
                strip_tracker_scripts(&String::from_utf8_lossy(body), &engine.blocked_domains);
            let mut new_head = String::new();
            for line in head.split("\r\n") {
                if !line.to_ascii_lowercase().starts_with("content-length:") {
                    new_head.push_str(line);
                    new_head.push_str("\r\n");
                }
            }
            new_head.push_str(&format!("Content-Length: {}\r\n\r\n", cleaned.len()));
            let _ = client.write_all(new_head.as_bytes());
            let _ = client.write_all(cleaned.as_bytes());
            return;
        }
    }
    let _ = client.write_all(&raw_resp);
}

pub fn run_proxy(listen_addr: &str, engine: SafaBrowserEngine) -> Result<(), String> {
    let listener = TcpListener::bind(listen_addr).map_err(|e| e.to_string())?;
    println!(
        "[safa-browser] HTTP filtering proxy listening on http://{}",
        listen_addr
    );
    for stream in listener.incoming().flatten() {
        let eng = engine.clone();
        thread::spawn(move || handle_proxy_client(stream, eng));
    }
    Ok(())
}

fn flag_val(args: &[String], key: &str) -> Option<String> {
    args.windows(2).find(|w| w[0] == key).map(|w| w[1].clone())
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        println!("safa-browser v2.0.0 — --status | --inspect <url> [--json] | --proxy [--listen addr] | --doh-encode <domain> | --parental-init <file> --pin <pin> [--level family] | --parental-check <file> <url> | --bookmark-add <file> <title> <url> | --bookmark-list <file>");
        return;
    }

    let mut engine = SafaBrowserEngine::new();
    if let Some(rp) = flag_val(&args, "--rules") {
        if let Err(e) = engine.load_custom_rules(&rp) {
            eprintln!("Error: {}", e);
            std::process::exit(1);
        }
    }
    if let Some(ap) = flag_val(&args, "--audit-log") {
        engine.audit_log_path = Some(PathBuf::from(ap));
    }

    match args[1].as_str() {
        "--status" => {
            println!(
                "safa-browser v2.0.0 | DoH={} | BlockedDomains={} | KeywordRules={}",
                engine.doh_primary,
                engine.blocked_domains.len(),
                engine.filter_rules.len()
            );
        }
        "--inspect" if args.len() >= 3 => {
            let d = engine.evaluate_and_log(&args[2]);
            if args.iter().any(|a| a == "--json") {
                println!("{}", serde_json::to_string_pretty(&d).unwrap());
            } else if d.allowed {
                println!("[ALLOWED] {}", d.url);
            } else {
                println!("[BLOCKED] {} [{}]", d.url, d.category.unwrap_or_default());
                std::process::exit(2);
            }
        }
        "--doh-encode" if args.len() >= 3 => match build_dns_query(&args[2], 0x4853) {
            Ok(pkt) => println!("{}", hex_encode(&pkt)),
            Err(e) => {
                eprintln!("Error: {}", e);
                std::process::exit(1);
            }
        },
        "--parental-init" if args.len() >= 3 => {
            let pin = flag_val(&args, "--pin").unwrap_or_default();
            let level = flag_val(&args, "--level").unwrap_or_else(|| "family".into());
            match ParentalPolicy::create(&pin, &level) {
                Ok(p) => {
                    fs::write(&args[2], serde_json::to_string_pretty(&p).unwrap()).unwrap();
                    println!("Parental policy initialized ({}) at {}", p.level, args[2]);
                }
                Err(e) => {
                    eprintln!("Error: {}", e);
                    std::process::exit(1);
                }
            }
        }
        "--parental-check" if args.len() >= 4 => {
            let raw = fs::read_to_string(&args[2]).expect("read policy");
            let policy: ParentalPolicy = serde_json::from_str(&raw).expect("parse policy");
            for d in &policy.extra_blocked_domains {
                engine.blocked_domains.insert(d.to_lowercase());
            }
            let d = engine.evaluate_and_log(&args[3]);
            if !d.allowed {
                println!(
                    "[PARENTAL_BLOCKED] {} [{}]",
                    d.url,
                    d.category.unwrap_or_default()
                );
                std::process::exit(2);
            }
            println!("[PARENTAL_ALLOWED] {}", d.url);
        }
        "--bookmark-add" if args.len() >= 5 => {
            let mut list: Vec<Bookmark> = fs::read_to_string(&args[2])
                .ok()
                .and_then(|s| serde_json::from_str(&s).ok())
                .unwrap_or_default();
            list.push(Bookmark {
                title: args[3].clone(),
                url: args[4].clone(),
                added_unix: SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| d.as_secs())
                    .unwrap_or(0),
            });
            fs::write(&args[2], serde_json::to_string_pretty(&list).unwrap()).unwrap();
            println!("Bookmark saved ({} total).", list.len());
        }
        "--bookmark-list" if args.len() >= 3 => {
            let list: Vec<Bookmark> = fs::read_to_string(&args[2])
                .ok()
                .and_then(|s| serde_json::from_str(&s).ok())
                .unwrap_or_default();
            println!("{}", serde_json::to_string_pretty(&list).unwrap());
        }
        "--vault-add" if args.len() >= 6 => {
            let master = flag_val(&args, "--master").unwrap_or_default();
            let p = PathBuf::from(&args[2]);
            let mut creds = load_password_vault(&p, &master).unwrap_or_else(|e| {
                eprintln!("Error: {}", e);
                std::process::exit(1);
            });
            creds.retain(|c| c.origin != args[3]);
            creds.push(VaultCredential {
                origin: args[3].clone(),
                username: args[4].clone(),
                password: args[5].clone(),
            });
            save_password_vault(&p, &master, &creds).expect("save vault");
            println!("Saved encrypted credential for {}", args[3]);
        }
        "--vault-get" if args.len() >= 4 => {
            let master = flag_val(&args, "--master").unwrap_or_default();
            let p = PathBuf::from(&args[2]);
            match load_password_vault(&p, &master) {
                Ok(creds) => {
                    if let Some(c) = creds.into_iter().find(|c| c.origin == args[3]) {
                        println!("{}", serde_json::to_string_pretty(&c).unwrap());
                    } else {
                        eprintln!("Origin not found");
                        std::process::exit(2);
                    }
                }
                Err(e) => {
                    eprintln!("Error: {}", e);
                    std::process::exit(1);
                }
            }
        }
        "--vault-list" if args.len() >= 3 => {
            let master = flag_val(&args, "--master").unwrap_or_default();
            match load_password_vault(Path::new(&args[2]), &master) {
                Ok(creds) => {
                    let origins: Vec<String> = creds.into_iter().map(|c| c.origin).collect();
                    println!("{}", serde_json::to_string_pretty(&origins).unwrap());
                }
                Err(e) => {
                    eprintln!("Error: {}", e);
                    std::process::exit(1);
                }
            }
        }
        "--screentime-log" if args.len() >= 5 => {
            let p = PathBuf::from(&args[2]);
            let mut st = ScreenTimeStore::load(&p);
            let secs: u64 = args[4].parse().unwrap_or(0);
            st.log_time(&args[3], secs);
            st.save(&p).expect("save screentime");
            println!(
                "Logged {}s for {} (total {}s)",
                secs,
                args[3],
                st.total_seconds()
            );
        }
        "--screentime-report" if args.len() >= 3 => {
            let st = ScreenTimeStore::load(Path::new(&args[2]));
            let limit: u64 = flag_val(&args, "--daily-limit")
                .and_then(|v| v.parse().ok())
                .unwrap_or(7200);
            let total = st.total_seconds();
            println!(
                "{}",
                serde_json::to_string_pretty(&serde_json::json!({
                    "total_seconds": total,
                    "daily_limit_seconds": limit,
                    "limit_exceeded": total > limit,
                    "domains": st.domains_seconds
                }))
                .unwrap()
            );
            if total > limit {
                std::process::exit(2);
            }
        }
        "--reader-mode" if args.len() >= 3 => {
            let html = fs::read_to_string(&args[2]).expect("read html");
            println!("{}", extract_reader_mode(&html));
        }
        "--proxy" => {
            let listen = flag_val(&args, "--listen").unwrap_or_else(|| "127.0.0.1:8888".into());
            if let Err(e) = run_proxy(&listen, engine) {
                eprintln!("Proxy error: {}", e);
                std::process::exit(1);
            }
        }
        "--list-categories" => {
            let mut cats: Vec<String> = engine
                .filter_rules
                .iter()
                .map(|r| r.category.clone())
                .collect();
            cats.sort();
            cats.dedup();
            for c in cats {
                println!("  - {}", c);
            }
        }
        _ => {
            eprintln!("Unknown command");
            std::process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_domain_and_subdomain_matching() {
        let eng = SafaBrowserEngine::new();
        assert!(eng.inspect_url("https://doubleclick.net/ad").is_err());
        assert!(eng.inspect_url("https://ads.doubleclick.net/x").is_err());
        assert!(eng.inspect_url("https://notdoubleclick.net/ok").is_ok());
        assert!(eng.inspect_url("https://quran.com/surah/1").is_ok());
    }

    #[test]
    fn word_boundary_rules_avoid_false_positives() {
        let eng = SafaBrowserEngine::new();
        assert!(eng.inspect_url("https://online-casino.com/play").is_err());
        assert!(eng.inspect_url("https://example.com/casinoware").is_ok());
    }

    #[test]
    fn dns_wire_encode_and_parse_a_record() {
        let q = build_dns_query("quran.com", 0x1234).unwrap();
        assert_eq!(&q[0..2], &[0x12, 0x34]);
        // Append synthetic answer section pointing to 93.184.216.34
        let mut resp = q.clone();
        resp[6] = 0;
        resp[7] = 1; // ANCOUNT = 1
        resp.extend_from_slice(&[
            0xC0, 0x0C, 0x00, 0x01, 0x00, 0x01, 0x00, 0x00, 0x00, 0x3C, 0x00, 0x04,
        ]);
        resp.extend_from_slice(&[93, 184, 216, 34]);
        let ips = parse_dns_response_a(&resp).unwrap();
        assert_eq!(ips, vec![Ipv4Addr::new(93, 184, 216, 34)]);
    }

    #[test]
    fn parental_policy_and_tracker_script_stripper() {
        let mut p = ParentalPolicy::create("4829", "strict").unwrap();
        assert!(p.verify_pin("4829"));
        assert!(!p.verify_pin("0000"));
        p.quiet_hour_start = Some(22);
        p.quiet_hour_end = Some(6);
        assert!(p.is_quiet_hour(23));
        assert!(!p.is_quiet_hour(12));

        let eng = SafaBrowserEngine::new();
        let html = "<html><head><script src='https://google-analytics.com/ga.js'></script><script>ok()</script></head></html>";
        let clean = strip_tracker_scripts(html, &eng.blocked_domains);
        assert!(!clean.contains("google-analytics.com"));
        assert!(clean.contains("ok()"));
    }

    #[test]
    fn live_loopback_proxy_blocks_and_forwards_with_stripping() {
        let origin = TcpListener::bind("127.0.0.1:0").unwrap();
        let origin_addr = origin.local_addr().unwrap();
        thread::spawn(move || {
            if let Ok((mut s, _)) = origin.accept() {
                let mut r = [0u8; 512];
                let _ = s.read(&mut r);
                let body = "<script src='https://doubleclick.net/ad.js'></script><p>HALAL_OK</p>";
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = s.write_all(resp.as_bytes());
            }
        });

        let proxy = TcpListener::bind("127.0.0.1:0").unwrap();
        let proxy_addr = proxy.local_addr().unwrap();
        let eng = SafaBrowserEngine::new();
        thread::spawn(move || {
            for _ in 0..2 {
                if let Ok((c, _)) = proxy.accept() {
                    handle_proxy_client(c, eng.clone());
                }
            }
        });

        let mut c1 = TcpStream::connect(proxy_addr).unwrap();
        c1.write_all(b"GET http://online-casino.example/play HTTP/1.1\r\nHost: online-casino.example\r\n\r\n").unwrap();
        let mut r1 = String::new();
        c1.read_to_string(&mut r1).unwrap();
        assert!(r1.starts_with("HTTP/1.1 403 Forbidden"));

        let mut c2 = TcpStream::connect(proxy_addr).unwrap();
        c2.write_all(
            format!(
                "GET http://{}/ HTTP/1.1\r\nHost: {}\r\n\r\n",
                origin_addr, origin_addr
            )
            .as_bytes(),
        )
        .unwrap();
        let mut r2 = String::new();
        c2.read_to_string(&mut r2).unwrap();
        assert!(r2.starts_with("HTTP/1.1 200 OK"));
        assert!(r2.contains("HALAL_OK"));
        assert!(!r2.contains("doubleclick.net"));
    }

    #[test]
    fn password_vault_screentime_and_reader_mode() {
        let vp = env::temp_dir().join("safa_vault_test.json");
        let _ = fs::remove_file(&vp);
        let creds = vec![VaultCredential {
            origin: "https://quran.com".into(),
            username: "ahmed".into(),
            password: "SecretPassword99!".into(),
        }];
        save_password_vault(&vp, "MasterKey123!", &creds).unwrap();
        assert!(load_password_vault(&vp, "WrongMaster").is_err());
        let loaded = load_password_vault(&vp, "MasterKey123!").unwrap();
        assert_eq!(loaded[0].password, "SecretPassword99!");
        let _ = fs::remove_file(&vp);

        let mut st = ScreenTimeStore::default();
        st.log_time("quran.com", 600);
        st.log_time("news.example", 300);
        assert_eq!(st.total_seconds(), 900);

        let html = "<html><nav>MENU</nav><script>evil()</script><article><h1>Salaam</h1><p>Read Quran daily.</p></article><footer>Ads</footer></html>";
        let clean = extract_reader_mode(html);
        assert!(clean.contains("Salaam") && clean.contains("Read Quran daily."));
        assert!(!clean.contains("MENU") && !clean.contains("evil()") && !clean.contains("Ads"));
    }
}
