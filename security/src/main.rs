//! Amanah Security Suite.
//!
//! This file holds the scanner, the permission database and the original
//! commands. Protection that runs on a live system is in the modules.

#[cfg(not(target_os = "linux"))]
compile_error!("halal-security uses Linux kernel interfaces");

mod behaviour;
mod commands;
mod firewall;
mod launch;
mod mounts;
mod procfs;
mod quarantine;
mod realtime;
mod units;
mod vpn;

use quarantine::{quarantine_add, quarantine_list, quarantine_purge, quarantine_restore, SafeFile};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fs;
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Larger files are searched only up to here. Their hash is still complete.
pub const MAX_SCAN_BYTES: u64 = 10 * 1024 * 1024;

/// The industry's harmless test file. Split so that this program does not
/// contain it.
const EICAR: [&str; 2] = [
    "X5O!P%@AP[4\\PZX54(P^)7CC)7}$EICAR-STANDARD",
    "-ANTIVIRUS-TEST-FILE!$H+H*",
];

/// Writes a file that only its owner can read, in one step.
pub fn write_private(path: &Path, data: &[u8]) -> Result<(), String> {
    let name = path
        .file_name()
        .ok_or_else(|| format!("{} is not a file", path.display()))?
        .to_string_lossy();
    let tmp = path.with_file_name(format!(".{}.{}", name, std::process::id()));
    let _ = fs::remove_file(&tmp);
    let written = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&tmp)
        .and_then(|mut f| f.write_all(data).and_then(|_| f.sync_all()))
        .and_then(|_| fs::rename(&tmp, path));
    written.map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("{}: {}", path.display(), e)
    })
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EbpfFilterConfig {
    #[serde(default)]
    pub blocked_telemetry_cidrs: Vec<String>,
    #[serde(default)]
    pub blocked_domains: Vec<String>,
    #[serde(default)]
    pub blocked_ports: Vec<BlockedPort>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlockedPort {
    pub protocol: String,
    pub port: u16,
    #[serde(default)]
    pub reason: String,
}

#[derive(Debug, Clone)]
pub enum YaraPattern {
    Text {
        text: String,
        nocase: bool,
        wide: bool,
    },
    Hex {
        label: String,
        bytes: Vec<u8>,
    },
    /// SHA-256 digests of whole files.
    Digests(BTreeSet<String>),
}

#[derive(Debug, Clone)]
pub struct YaraRule {
    pub name: String,
    pub description: String,
    pub severity: String,
    pub patterns: Vec<YaraPattern>,
    pub require_all: bool,
    /// Identifies malware for certain, so matches are quarantined
    /// automatically. Other rules are only a reason to look.
    pub confirmed: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ScanFinding {
    pub file: String,
    pub sha256: String,
    pub binary_type: &'static str,
    pub rule: String,
    pub severity: String,
    pub description: String,
    pub matched_patterns: Vec<String>,
    pub confirmed: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ScanReport {
    pub target: String,
    pub files_scanned: usize,
    pub rules_loaded: usize,
    pub findings: Vec<ScanFinding>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PermissionGrant {
    pub granted: bool,
    pub expires_at_unix: Option<u64>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct PermissionStore {
    pub apps: BTreeMap<String, BTreeMap<String, PermissionGrant>>,
}

impl PermissionStore {
    /// Unlike `load`, tells a damaged file from a missing one.
    pub fn load_strict(path: &Path) -> Result<Self, String> {
        match fs::read(path) {
            Ok(raw) => serde_json::from_slice(&raw)
                .map_err(|e| format!("Corrupt {}: {}", path.display(), e)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(format!("{}: {}", path.display(), e)),
        }
    }

    /// Changes the file while no other process does.
    pub fn update(path: &Path, change: impl FnOnce(&mut Self)) -> Result<(), String> {
        let mut lock = path.as_os_str().to_owned();
        lock.push(".lock");
        let lock = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .mode(0o600)
            .open(&lock)
            .map_err(|e| format!("{}: {}", path.display(), e))?;
        lock.lock().map_err(|e| e.to_string())?;
        let mut store = Self::load_strict(path)?;
        change(&mut store);
        store.save(path)
    }

    pub fn load(path: &Path) -> Self {
        fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        let data = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        write_private(path, &data)
    }

    pub fn grant(&mut self, app: &str, perm: &str, ttl_secs: Option<u64>, now: u64) {
        let expires = ttl_secs.map(|t| now.saturating_add(t));
        self.apps.entry(app.to_string()).or_default().insert(
            perm.to_lowercase(),
            PermissionGrant {
                granted: true,
                expires_at_unix: expires,
            },
        );
    }

    pub fn revoke(&mut self, app: &str, perm: &str) {
        if let Some(perms) = self.apps.get_mut(app) {
            perms.remove(&perm.to_lowercase());
        }
    }

    pub fn is_allowed(&self, app: &str, perm: &str, now: u64) -> bool {
        self.apps
            .get(app)
            .and_then(|m| m.get(&perm.to_lowercase()))
            .map(|g| g.granted && g.expires_at_unix.is_none_or(|exp| now < exp))
            .unwrap_or(false)
    }
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    h.finalize().iter().map(|b| format!("{:02x}", b)).collect()
}

pub fn detect_binary_type(bytes: &[u8]) -> &'static str {
    if bytes.starts_with(b"\x7fELF") {
        "ELF"
    } else if bytes.starts_with(b"MZ") {
        "PE"
    } else if bytes.starts_with(b"#!") {
        "Script"
    } else {
        "Data"
    }
}

pub fn default_rules() -> Vec<YaraRule> {
    vec![
        YaraRule {
            name: "EICAR_Test_File".into(),
            description: "Standard antivirus test file".into(),
            severity: "CRITICAL".into(),
            patterns: vec![YaraPattern::Text {
                text: EICAR.concat(),
                nocase: false,
                wide: false,
            }],
            require_all: true,
            confirmed: true,
        },
        YaraRule {
            name: "HalalGuard_Keylogger_Behavior".into(),
            description: "Direct hardware keyboard grabbing or keylogging indicator".into(),
            severity: "CRITICAL".into(),
            patterns: vec![
                YaraPattern::Text {
                    text: "/dev/input/event".into(),
                    nocase: false,
                    wide: false,
                },
                YaraPattern::Text {
                    text: "EVIOCGRAB".into(),
                    nocase: false,
                    wide: false,
                },
            ],
            require_all: true,
            confirmed: false,
        },
        YaraRule {
            name: "HalalGuard_Telemetry_Collector".into(),
            description: "Background telemetry or analytics endpoint indicator".into(),
            severity: "HIGH".into(),
            patterns: vec![
                YaraPattern::Text {
                    text: "telemetry.org".into(),
                    nocase: true,
                    wide: false,
                },
                YaraPattern::Text {
                    text: "metrics_uploader".into(),
                    nocase: true,
                    wide: false,
                },
                YaraPattern::Text {
                    text: "/ping/analytics".into(),
                    nocase: true,
                    wide: false,
                },
                YaraPattern::Text {
                    text: "google-analytics.com".into(),
                    nocase: true,
                    wide: false,
                },
            ],
            require_all: false,
            confirmed: false,
        },
        YaraRule {
            name: "HalalGuard_Reverse_Shell".into(),
            description: "Socket + shell spawning reverse shell indicator".into(),
            severity: "CRITICAL".into(),
            patterns: vec![
                YaraPattern::Text {
                    text: "/bin/sh".into(),
                    nocase: false,
                    wide: false,
                },
                YaraPattern::Text {
                    text: "socket".into(),
                    nocase: true,
                    wide: false,
                },
                YaraPattern::Text {
                    text: "dup2".into(),
                    nocase: true,
                    wide: false,
                },
            ],
            require_all: true,
            confirmed: false,
        },
    ]
}

/// A rule from a list of known malware: one SHA-256 per line, optionally
/// followed by other columns. `#` starts a comment. MalwareBazaar exports and
/// `sha256sum` output have this form.
pub fn digest_rule(text: &str) -> Result<YaraRule, String> {
    let mut digests = BTreeSet::new();
    for line in text.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let first = line.split([',', ';', ' ', '\t']).next().unwrap_or("");
        let digest = first.trim_matches('"').to_ascii_lowercase();
        if digest.len() != 64 || !digest.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(format!("'{}' is not a SHA-256 digest", first));
        }
        digests.insert(digest);
    }
    if digests.is_empty() {
        return Err("The malware list is empty".into());
    }
    Ok(YaraRule {
        name: "Known_Malware".into(),
        description: "The file is on the list of known malware".into(),
        severity: "CRITICAL".into(),
        patterns: vec![YaraPattern::Digests(digests)],
        require_all: true,
        confirmed: true,
    })
}

fn parse_hex_sequence(s: &str) -> Option<Vec<u8>> {
    let inner = s.trim().strip_prefix('{')?.strip_suffix('}')?;
    let mut out = Vec::new();
    for tok in inner.split_whitespace() {
        out.push(u8::from_str_radix(tok, 16).ok()?);
    }
    if out.is_empty() {
        None
    } else {
        Some(out)
    }
}

pub fn parse_yara_file(content: &str) -> Vec<YaraRule> {
    let mut rules = Vec::new();
    let mut current: Option<YaraRule> = None;
    let mut section = "";

    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with("//") {
            continue;
        }
        if let Some(rest) = line.strip_prefix("rule ") {
            let name = rest
                .split_whitespace()
                .next()
                .unwrap_or("unnamed")
                .trim_end_matches('{')
                .to_string();
            current = Some(YaraRule {
                name,
                description: "Custom YARA rule match".into(),
                severity: "MEDIUM".into(),
                patterns: Vec::new(),
                require_all: false,
                confirmed: false,
            });
            section = "";
            continue;
        }
        if line == "}" {
            if let Some(r) = current.take() {
                if !r.patterns.is_empty() {
                    rules.push(r);
                }
            }
            section = "";
            continue;
        }
        if let Some(ref mut r) = current {
            match line {
                "meta:" => {
                    section = "meta";
                    continue;
                }
                "strings:" => {
                    section = "strings";
                    continue;
                }
                "condition:" => {
                    section = "condition";
                    continue;
                }
                _ => {}
            }
            if section == "meta" {
                if let Some((k, v)) = line.split_once('=') {
                    let val = v.trim().trim_matches('"').to_string();
                    match k.trim() {
                        "description" => r.description = val,
                        "severity" => r.severity = val,
                        "confirmed" => r.confirmed = val == "true",
                        _ => {}
                    }
                }
            } else if section == "strings" {
                if let Some((_, rhs)) = line.split_once('=') {
                    let trimmed = rhs.trim();
                    if let Some(hex_bytes) = parse_hex_sequence(trimmed) {
                        r.patterns.push(YaraPattern::Hex {
                            label: trimmed.to_string(),
                            bytes: hex_bytes,
                        });
                    } else if let Some(start) = trimmed.find('"') {
                        if let Some(end_rel) = trimmed[start + 1..].find('"') {
                            let text = trimmed[start + 1..start + 1 + end_rel].to_string();
                            let mods = trimmed[start + 2 + end_rel..].to_lowercase();
                            r.patterns.push(YaraPattern::Text {
                                text,
                                nocase: mods.contains("nocase"),
                                wide: mods.contains("wide"),
                            });
                        }
                    }
                }
            } else if section == "condition" {
                let lc = line.to_lowercase();
                if lc.contains("all of them") || lc.contains(" and ") {
                    r.require_all = true;
                }
            }
        }
    }
    rules
}

fn contains_bytes(haystack: &[u8], needle: &[u8], nocase: bool) -> bool {
    if needle.is_empty() || needle.len() > haystack.len() {
        return false;
    }
    let first = needle[0];
    haystack[..=haystack.len() - needle.len()]
        .iter()
        .enumerate()
        .filter(|(_, b)| **b == first || (nocase && b.eq_ignore_ascii_case(&first)))
        .any(|(i, _)| {
            let w = &haystack[i..i + needle.len()];
            w == needle || (nocase && w.eq_ignore_ascii_case(needle))
        })
}

fn matches_pattern(data: &[u8], digest: &str, pat: &YaraPattern) -> Option<String> {
    match pat {
        YaraPattern::Digests(known) => known.get(digest).cloned(),
        YaraPattern::Hex { label, bytes } => {
            if contains_bytes(data, bytes, false) {
                Some(label.clone())
            } else {
                None
            }
        }
        YaraPattern::Text { text, nocase, wide } => {
            if contains_bytes(data, text.as_bytes(), *nocase) {
                return Some(text.clone());
            }
            if *wide {
                let mut wbytes = Vec::with_capacity(text.len() * 2);
                for b in text.bytes() {
                    wbytes.push(b);
                    wbytes.push(0);
                }
                if contains_bytes(data, &wbytes, *nocase) {
                    return Some(text.clone());
                }
            }
            None
        }
    }
}

pub fn scan_bytes(path_label: &str, data: &[u8], rules: &[YaraRule]) -> Vec<ScanFinding> {
    scan_with_digest(path_label, data, sha256_hex(data), rules)
}

/// Scans an open file. Its digest covers all of it, also beyond the part that
/// is searched.
pub fn scan_file(file: &SafeFile, rules: &[YaraRule]) -> Result<Vec<ScanFinding>, String> {
    let label = file.path.to_string_lossy();
    let data = file.read_start(MAX_SCAN_BYTES)?;
    if (data.len() as u64) < MAX_SCAN_BYTES {
        return Ok(scan_bytes(&label, &data, rules));
    }
    Ok(scan_with_digest(&label, &data, file.sha256()?, rules))
}

fn scan_with_digest(
    path_label: &str,
    data: &[u8],
    digest: String,
    rules: &[YaraRule],
) -> Vec<ScanFinding> {
    let mut findings = Vec::new();
    let btype = detect_binary_type(data);

    for rule in rules {
        let mut hits = Vec::new();
        for pat in &rule.patterns {
            if let Some(m) = matches_pattern(data, &digest, pat) {
                hits.push(m);
            }
        }
        let triggered = if rule.require_all {
            hits.len() == rule.patterns.len() && !hits.is_empty()
        } else {
            !hits.is_empty()
        };
        if triggered {
            findings.push(ScanFinding {
                file: path_label.to_string(),
                sha256: digest.clone(),
                binary_type: btype,
                rule: rule.name.clone(),
                severity: rule.severity.clone(),
                description: rule.description.clone(),
                matched_patterns: hits,
                confirmed: rule.confirmed,
            });
        }
    }
    findings
}

fn collect_files(target: &Path, out: &mut Vec<PathBuf>) {
    if target.is_file() {
        out.push(target.to_path_buf());
    } else if target.is_dir() {
        if let Ok(entries) = fs::read_dir(target) {
            for entry in entries.flatten() {
                let p = entry.path();
                // A link to a directory could lead back here for ever.
                if p.is_dir() && !p.is_symlink() {
                    collect_files(&p, out);
                } else if p.is_file() {
                    out.push(p);
                }
            }
        }
    }
}

pub fn scan_target(target: &Path, rules: &[YaraRule]) -> ScanReport {
    let mut files = Vec::new();
    let real = target.canonicalize();
    collect_files(real.as_deref().unwrap_or(target), &mut files);
    let (mut scanned, mut findings) = (0, Vec::new());
    for file in files.iter().filter(|f| !f.is_symlink()) {
        match SafeFile::open_resolved(file).and_then(|f| scan_file(&f, rules)) {
            Ok(found) => {
                scanned += 1;
                findings.extend(found);
            }
            Err(e) => eprintln!("[halalguard] not scanned: {}", e),
        }
    }
    ScanReport {
        target: target.to_string_lossy().to_string(),
        files_scanned: scanned,
        rules_loaded: rules.len(),
        findings,
    }
}

pub fn load_ebpf_config(path: &Path) -> EbpfFilterConfig {
    if let Ok(raw) = fs::read_to_string(path) {
        if let Ok(cfg) = serde_json::from_str::<EbpfFilterConfig>(&raw) {
            return cfg;
        }
    }
    EbpfFilterConfig {
        blocked_telemetry_cidrs: vec!["10.0.0.10/32".into(), "142.250.0.0/15".into()],
        blocked_domains: vec![
            "telemetry.microsoft.com".into(),
            "google-analytics.com".into(),
        ],
        blocked_ports: vec![BlockedPort {
            protocol: "UDP".into(),
            port: 1900,
            reason: "UPnP".into(),
        }],
    }
}

pub fn generate_nftables_rules(cfg: &EbpfFilterConfig) -> String {
    let mut out = String::from("#!/usr/sbin/nft -f\ntable inet halal_filter\ndelete table inet halal_filter\ntable inet halal_filter {\n    chain output {\n        type filter hook output priority 0; policy accept;\n");
    for cidr in &cfg.blocked_telemetry_cidrs {
        out.push_str(&format!("        ip daddr {} drop\n", cidr));
    }
    for bp in &cfg.blocked_ports {
        out.push_str(&format!(
            "        {} dport {} drop\n",
            bp.protocol.to_lowercase(),
            bp.port
        ));
    }
    out.push_str("    }\n}\n");
    out
}

pub fn generate_hosts_sinkhole(cfg: &EbpfFilterConfig) -> String {
    let mut out = String::from("# Halal OS Amanah Telemetry Sinkhole\n");
    for d in &cfg.blocked_domains {
        out.push_str(&format!("0.0.0.0 {}\n", d.trim_start_matches("*.")));
    }
    out
}

pub fn build_integrity_manifest(dir: &Path) -> BTreeMap<String, String> {
    let mut files = Vec::new();
    collect_files(dir, &mut files);
    let mut map = BTreeMap::new();
    for f in files {
        if let Ok(bytes) = fs::read(&f) {
            let rel = f
                .strip_prefix(dir)
                .unwrap_or(&f)
                .to_string_lossy()
                .replace('\\', "/");
            map.insert(rel, sha256_hex(&bytes));
        }
    }
    map
}

pub fn verify_integrity_manifest(dir: &Path, expected: &BTreeMap<String, String>) -> Vec<String> {
    let actual = build_integrity_manifest(dir);
    let mut diffs = Vec::new();
    for (k, v) in expected {
        match actual.get(k) {
            None => diffs.push(format!("MISSING: {}", k)),
            Some(av) if av != v => diffs.push(format!("MODIFIED: {}", k)),
            _ => {}
        }
    }
    for k in actual.keys() {
        if !expected.contains_key(k) {
            diffs.push(format!("ADDED: {}", k));
        }
    }
    diffs
}

pub fn watch_directory_once(
    dir: &Path,
    previous: &BTreeMap<String, String>,
    rules: &[YaraRule],
) -> (BTreeMap<String, String>, Vec<ScanFinding>) {
    let current = build_integrity_manifest(dir);
    let mut findings = Vec::new();
    for (rel, hash) in &current {
        if previous.get(rel) != Some(hash) {
            let full = dir.join(rel);
            if let Ok(bytes) = fs::read(&full) {
                findings.extend(scan_bytes(&full.to_string_lossy(), &bytes, rules));
            }
        }
    }
    (current, findings)
}

pub fn sandbox_profile(app_name: &str) -> String {
    format!(
        "bwrap --ro-bind /usr /usr --ro-bind /lib /lib --ro-bind /bin /bin --tmpfs /tmp --unshare-all --die-with-parent --new-session /usr/bin/{}",
        app_name
    )
}

pub fn generate_torrc() -> String {
    [
        "# Halal OS Amanah Hardened Tor Client Configuration",
        "ClientOnly 1",
        "SocksPort 127.0.0.1:9050 IsolateDestAddr IsolateDestPort",
        "DNSPort 127.0.0.1:9053",
        "TransPort 127.0.0.1:9040",
        "AutomapHostsOnResolve 1",
        "AvoidDiskWrites 1",
        "Sandbox 1",
    ]
    .join("\n")
        + "\n"
}

#[derive(Debug, Clone, Serialize)]
pub struct PhishingReport {
    pub url: String,
    pub risk_score: u32,
    pub verdict: &'static str,
    pub indicators: Vec<String>,
}

pub fn check_phishing_url(raw_url: &str) -> PhishingReport {
    let lower = raw_url.to_ascii_lowercase();
    let mut score = 0u32;
    let mut indicators = Vec::new();
    let stripped = lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("http://"))
        .unwrap_or(&lower);
    let authority = stripped.split('/').next().unwrap_or("");
    let host = authority
        .rsplit('@')
        .next()
        .unwrap_or(authority)
        .split(':')
        .next()
        .unwrap_or("");

    if authority.contains('@') {
        score += 40;
        indicators.push("URL contains '@' credential-obfuscation trick".into());
    }
    if host.contains("xn--") {
        score += 35;
        indicators.push("Punycode/IDN homograph domain ('xn--')".into());
    }
    if host.split('.').count() == 4 && host.split('.').all(|p| p.parse::<u8>().is_ok()) {
        score += 35;
        indicators.push("Raw IPv4 host instead of domain name".into());
    }
    if host.split('.').count() > 4 {
        score += 20;
        indicators.push("Excessive subdomain depth (>3 subdomains)".into());
    }
    if lower.starts_with("http://")
        && (lower.contains("login") || lower.contains("signin") || lower.contains("bank"))
    {
        score += 30;
        indicators.push("Insecure HTTP credential/login URL".into());
    }
    let brands = ["paypal", "apple", "google", "microsoft", "halal-id", "bank"];
    let lures = ["login", "verify", "secure", "update", "account", "suspend"];
    if brands.iter().any(|b| host.contains(b)) && lures.iter().any(|l| lower.contains(l)) {
        score += 25;
        indicators.push("Brand + urgency/credential lure token combination".into());
    }
    let risk_score = score.min(100);
    let verdict = if risk_score >= 60 {
        "HIGH_RISK_PHISHING"
    } else if risk_score >= 30 {
        "SUSPICIOUS"
    } else {
        "LOW_RISK"
    };
    PhishingReport {
        url: raw_url.to_string(),
        risk_score,
        verdict,
        indicators,
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct AuditCheckResult {
    pub check: String,
    pub passed: bool,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct SelfAuditReport {
    pub workspace: String,
    pub passed: usize,
    pub total: usize,
    pub checks: Vec<AuditCheckResult>,
}

/// A file's text, or that of all Go files in a directory except its tests.
fn read_sources(path: &Path) -> std::io::Result<String> {
    if !path.is_dir() {
        return fs::read_to_string(path);
    }
    let mut text = String::new();
    for entry in fs::read_dir(path)? {
        let p = entry?.path();
        let name = p.to_string_lossy();
        if name.ends_with(".go") && !name.ends_with("_test.go") {
            text.push_str(&fs::read_to_string(&p)?);
        }
    }
    Ok(text)
}

pub fn run_self_audit(workspace: &Path) -> SelfAuditReport {
    let mut checks = Vec::new();
    let check_file =
        |rel: &str, must_contain: &[&str], must_absent: &[&str], label: &str| match read_sources(
            &workspace.join(rel),
        ) {
            Ok(text) => {
                let miss: Vec<&&str> = must_contain
                    .iter()
                    .filter(|m| !text.contains(**m))
                    .collect();
                let bad: Vec<&&str> = must_absent.iter().filter(|m| text.contains(**m)).collect();
                let ok = miss.is_empty() && bad.is_empty();
                let detail = if ok {
                    format!("Verified {}", rel)
                } else {
                    format!("miss={:?} forbidden={:?}", miss, bad)
                };
                AuditCheckResult {
                    check: label.into(),
                    passed: ok,
                    detail,
                }
            }
            Err(_) => AuditCheckResult {
                check: label.into(),
                passed: false,
                detail: format!("Missing file {}", rel),
            },
        };

    checks.push(check_file(
        "cloud",
        &["VerifyJWT", "DecryptGCM"],
        &["halal_dev_master_key"],
        "No dev master-key bypass in Cloud API",
    ));
    checks.push(check_file(
        "cloud/auth.go",
        &["pbkdf2"],
        &[],
        "PBKDF2 password hashing in Cloud Auth",
    ));
    checks.push(check_file(
        "display-manager/src/main.rs",
        &["pbkdf2_sha256", "verify_totp"],
        &[],
        "PBKDF2 + TOTP in halaldm",
    ));
    checks.push(check_file(
        "app-store/crypto.go",
        &["ed25519"],
        &[],
        "Ed25519 signing in App Store",
    ));
    checks.push(check_file(
        "package-manager/src/main.rs",
        &["ed25519_dalek"],
        &[],
        "Ed25519 verification in halalpkg",
    ));
    checks.push(check_file(
        "filesystems/src/main.rs",
        &["Aes256Gcm", "ChaCha20Poly1305"],
        &[],
        "Dual AEAD encryption in halalfs",
    ));
    checks.push(check_file(
        ".gitignore",
        &["jwt.secret", "ed25519_root.key", "amina_knowledge.db"],
        &[],
        "Secrets & runtime DBs excluded in .gitignore",
    ));

    let passed = checks.iter().filter(|c| c.passed).count();
    let total = checks.len();
    SelfAuditReport {
        workspace: workspace.to_string_lossy().to_string(),
        passed,
        total,
        checks,
    }
}

fn flag_val(args: &[String], key: &str) -> Option<String> {
    args.windows(2).find(|w| w[0] == key).map(|w| w[1].clone())
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        println!("halal-security v2.2.0 — --scan | --watch | --generate-rules | --generate-hosts | --block-telemetry | --sandbox | --integrity-init | --integrity-verify | --perm-grant | --perm-revoke | --perm-check | --perm-audit");
        println!("{}", commands::HELP);
        return;
    }

    if let Some(result) = commands::run(&args) {
        match result {
            Ok(code) => std::process::exit(code),
            Err(e) => {
                eprintln!("Error: {}", e);
                std::process::exit(1);
            }
        }
    }

    let json_mode = args.iter().any(|a| a == "--json");
    let perm_path = PathBuf::from(
        flag_val(&args, "--perm-db").unwrap_or_else(|| "halal_permissions.json".into()),
    );
    let cfg = match flag_val(&args, "--config") {
        // A file that was asked for must not be replaced by the defaults.
        Some(p) => fs::read(&p)
            .map_err(|e| e.to_string())
            .and_then(|raw| serde_json::from_slice(&raw).map_err(|e| e.to_string()))
            .unwrap_or_else(|e| {
                eprintln!("Error: {}: {}", p, e);
                std::process::exit(1);
            }),
        None => load_ebpf_config(Path::new("security/ebpf_filter.json")),
    };

    match args[1].as_str() {
        "--scan" if args.len() >= 3 => {
            let target = Path::new(&args[2]);
            if !target.exists() {
                eprintln!("Error: target '{}' not found", args[2]);
                std::process::exit(1);
            }
            let rules = commands::load_rules(&args).unwrap_or_else(|e| {
                eprintln!("Error: {}", e);
                std::process::exit(1);
            });
            let report = scan_target(target, &rules);
            if json_mode {
                println!("{}", serde_json::to_string_pretty(&report).unwrap());
            } else {
                println!(
                    "Scanned {} file(s) with {} rule(s) -> {} finding(s).",
                    report.files_scanned,
                    report.rules_loaded,
                    report.findings.len()
                );
                for f in &report.findings {
                    println!(
                        "  [{}] {} ({}) -> {}",
                        f.severity, f.file, f.binary_type, f.rule
                    );
                }
            }
            if !report.findings.is_empty() {
                std::process::exit(2);
            }
        }
        "--watch" if args.len() >= 3 => {
            let dir = Path::new(&args[2]);
            let cycles: usize = flag_val(&args, "--cycles")
                .and_then(|v| v.parse().ok())
                .unwrap_or(1);
            let interval_ms: u64 = flag_val(&args, "--interval-ms")
                .and_then(|v| v.parse().ok())
                .unwrap_or(200);
            let rules = default_rules();
            let mut state = build_integrity_manifest(dir);
            for _ in 0..cycles {
                thread::sleep(Duration::from_millis(interval_ms));
                let (next, hits) = watch_directory_once(dir, &state, &rules);
                for f in &hits {
                    println!("[WATCH_ALERT] {} -> {}", f.file, f.rule);
                }
                state = next;
            }
        }
        "--perm-grant" if args.len() >= 4 => {
            let ttl = flag_val(&args, "--ttl").and_then(|v| v.parse().ok());
            if flag_val(&args, "--ttl").is_some() && ttl.is_none() {
                // Ignoring it would turn a temporary permission into a lasting one.
                eprintln!("Error: --ttl needs a number of seconds");
                std::process::exit(1);
            }
            let change = |s: &mut PermissionStore| s.grant(&args[2], &args[3], ttl, now_unix());
            if let Err(e) = PermissionStore::update(&perm_path, change) {
                eprintln!("Error: {}", e);
                std::process::exit(1);
            }
            println!("Granted '{}' -> '{}'", args[2], args[3]);
        }
        "--perm-revoke" if args.len() >= 4 => {
            let change = |s: &mut PermissionStore| s.revoke(&args[2], &args[3]);
            if let Err(e) = PermissionStore::update(&perm_path, change) {
                eprintln!("Error: {}", e);
                std::process::exit(1);
            }
            println!("Revoked '{}' -> '{}'", args[2], args[3]);
        }
        "--perm-check" if args.len() >= 4 => {
            let store = PermissionStore::load(&perm_path);
            if store.is_allowed(&args[2], &args[3], now_unix()) {
                println!("ALLOWED");
            } else {
                println!("DENIED");
                std::process::exit(2);
            }
        }
        "--perm-audit" => {
            let store = PermissionStore::load(&perm_path);
            println!("{}", serde_json::to_string_pretty(&store).unwrap());
        }
        "--generate-rules" => print!("{}", generate_nftables_rules(&cfg)),
        "--generate-hosts" => print!("{}", generate_hosts_sinkhole(&cfg)),
        "--block-telemetry" => {
            let rules = generate_nftables_rules(&cfg);
            if args.iter().any(|a| a == "--dry-run") {
                print!("{}", rules);
                return;
            }
            if let Err(e) = firewall::run_nft(&rules) {
                eprintln!("[halalfire] {}", e);
                std::process::exit(1);
            }
            println!("[halalfire] Applied nftables rules successfully.");
        }
        "--sandbox" => {
            let app = args.get(2).map(|s| s.as_str()).unwrap_or("safa-browser");
            println!("{}", sandbox_profile(app));
        }
        "--integrity-init" if args.len() >= 4 => {
            let manifest = build_integrity_manifest(Path::new(&args[2]));
            fs::write(&args[3], serde_json::to_string_pretty(&manifest).unwrap())
                .expect("write manifest");
            println!("Wrote {} file digests to {}", manifest.len(), args[3]);
        }
        "--integrity-verify" if args.len() >= 4 => {
            let raw = fs::read_to_string(&args[3]).expect("read manifest");
            let expected: BTreeMap<String, String> = serde_json::from_str(&raw).unwrap();
            let diffs = verify_integrity_manifest(Path::new(&args[2]), &expected);
            if diffs.is_empty() {
                println!("Integrity OK: {} file(s) verified.", expected.len());
            } else {
                for d in &diffs {
                    eprintln!("  {}", d);
                }
                std::process::exit(2);
            }
        }
        "--status" => {
            println!(
                "halal-security v2.2.0 | CIDRs={} | Domains={} | Rules={} | Features=quarantine,geoblock,tor,wg,phish,clipboard,self-audit",
                cfg.blocked_telemetry_cidrs.len(),
                cfg.blocked_domains.len(),
                default_rules().len()
            );
        }
        "--quarantine-add" if args.len() >= 3 => {
            let qdir = PathBuf::from(
                flag_val(&args, "--quarantine-dir").unwrap_or_else(|| "halal_quarantine".into()),
            );
            let reason = flag_val(&args, "--reason").unwrap_or_else(|| "Policy/YARA match".into());
            match quarantine_add(Path::new(&args[2]), &qdir, &reason) {
                Ok(rec) => println!("{}", serde_json::to_string_pretty(&rec).unwrap()),
                Err(e) => {
                    eprintln!("Error: {}", e);
                    std::process::exit(1);
                }
            }
        }
        "--quarantine-list" => {
            let qdir = PathBuf::from(
                flag_val(&args, "--quarantine-dir").unwrap_or_else(|| "halal_quarantine".into()),
            );
            println!(
                "{}",
                serde_json::to_string_pretty(&quarantine_list(&qdir)).unwrap()
            );
        }
        "--quarantine-restore" if args.len() >= 3 => {
            let qdir = PathBuf::from(
                flag_val(&args, "--quarantine-dir").unwrap_or_else(|| "halal_quarantine".into()),
            );
            match quarantine_restore(&args[2], &qdir) {
                Ok(p) => println!("Restored {}", p),
                Err(e) => {
                    eprintln!("Error: {}", e);
                    std::process::exit(1);
                }
            }
        }
        "--quarantine-purge" if args.len() >= 3 => {
            let qdir = PathBuf::from(
                flag_val(&args, "--quarantine-dir").unwrap_or_else(|| "halal_quarantine".into()),
            );
            if let Err(e) = quarantine_purge(&args[2], &qdir) {
                eprintln!("Error: {}", e);
                std::process::exit(1);
            }
            println!("Purged {}", args[2]);
        }
        "--tor-config" => print!("{}", generate_torrc()),
        "--check-phish" if args.len() >= 3 => {
            let rep = check_phishing_url(&args[2]);
            println!("{}", serde_json::to_string_pretty(&rep).unwrap());
            if rep.risk_score >= 60 {
                std::process::exit(2);
            }
        }
        "--self-audit" => {
            let root = args
                .get(2)
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("."));
            let rep = run_self_audit(&root);
            println!("{}", serde_json::to_string_pretty(&rep).unwrap());
            if rep.passed < rep.total {
                std::process::exit(2);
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
    fn yara_parser_supports_text_and_hex_patterns() {
        let sample = r#"
        rule Test_ELF_Hex {
            meta:
                description = "ELF magic"
                severity = "High"
            strings:
                $elf = { 7F 45 4C 46 }
            condition:
                any of them
        }"#;
        let rules = parse_yara_file(sample);
        assert_eq!(rules.len(), 1);
        assert_eq!(scan_bytes("bin", b"\x7fELF\x02\x01", &rules).len(), 1);
        assert!(scan_bytes("txt", b"clean text", &rules).is_empty());
    }

    #[test]
    fn granular_permissions_and_ttl_expiration() {
        let mut store = PermissionStore::default();
        store.grant("safa-browser", "camera", Some(60), 1000);
        assert!(store.is_allowed("safa-browser", "camera", 1030));
        assert!(!store.is_allowed("safa-browser", "camera", 1061)); // expired!
        store.grant("safa-browser", "network", None, 1000);
        assert!(store.is_allowed("safa-browser", "network", 999_999));
        store.revoke("safa-browser", "network");
        assert!(!store.is_allowed("safa-browser", "network", 1000));
    }

    #[test]
    fn watcher_and_integrity_detect_new_threats() {
        let dir = env::temp_dir().join("halal_sec_watch_test");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let baseline = build_integrity_manifest(&dir);
        fs::write(dir.join("evil.txt"), "http://telemetry.org/ping/analytics").unwrap();
        let (_, hits) = watch_directory_once(&dir, &baseline, &default_rules());
        assert_eq!(hits.len(), 1);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn nftables_and_hosts_generation() {
        let cfg = load_ebpf_config(Path::new("ebpf_filter.json"));
        assert!(generate_nftables_rules(&cfg).contains("table inet halal_filter"));
        assert!(generate_hosts_sinkhole(&cfg).contains("0.0.0.0"));
    }

    #[test]
    fn quarantine_add_list_restore_and_purge() {
        let base = env::temp_dir().join("halal_sec_quarantine_test");
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();
        let target = base.join("suspect.bin");
        let qdir = base.join("q");
        fs::write(&target, b"MZ-SUSPECT-PAYLOAD").unwrap();

        let rec = quarantine_add(&target, &qdir, "test rule").unwrap();
        assert!(!target.exists());
        assert_eq!(quarantine_list(&qdir).len(), 1);
        let qbin_bytes = fs::read(qdir.join(format!("{}.qbin", rec.id))).unwrap();
        assert_ne!(qbin_bytes, b"MZ-SUSPECT-PAYLOAD");

        quarantine_restore(&rec.id, &qdir).unwrap();
        assert_eq!(fs::read(&target).unwrap(), b"MZ-SUSPECT-PAYLOAD");

        let rec2 = quarantine_add(&target, &qdir, "purge test").unwrap();
        quarantine_purge(&rec2.id, &qdir).unwrap();
        assert!(quarantine_list(&qdir).is_empty());
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn phishing_and_tor() {
        let bad = check_phishing_url("http://paypal-login@xn--pple-43d.example/verify");
        assert!(bad.risk_score >= 60);
        assert_eq!(bad.verdict, "HIGH_RISK_PHISHING");
        let ok = check_phishing_url("https://quran.com/1");
        assert_eq!(ok.verdict, "LOW_RISK");
        assert!(generate_torrc().contains("IsolateDestAddr"));
    }

    #[test]
    fn self_audit_passes_on_workspace_root() {
        let ws = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let rep = run_self_audit(ws);
        assert_eq!(rep.passed, rep.total, "Audit failures: {:?}", rep.checks);
    }
}
