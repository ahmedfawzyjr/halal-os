//! Halal OS Display Manager (halaldm v2.0)
//! Features:
//!   - Salted PBKDF2-HMAC-SHA256 credential store & 5-failure lockout
//!   - Fail-closed 128-d cosine-similarity biometric matching
//!   - FIDO2/WebAuthn-style Ed25519 challenge-response hardware key auth
//!   - RFC 6238 TOTP 2FA verification (HMAC-SHA1, ±1 step window)
//!   - JSONL session audit logging
//!   - Real 12-method astronomical prayer scheduler & 5-minute Adhan dimming

mod prayer;

use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use hmac::{Hmac, Mac};
use prayer::{calculate_prayer_times, CalculationMethod};
use rand::rngs::OsRng;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha1::Sha1;
use sha2::Sha256;
use std::collections::HashMap;
use std::env;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

type HmacSha256 = Hmac<Sha256>;
type HmacSha1 = Hmac<Sha1>;

const PBKDF2_ITERS: u32 = 100_000;
const MAX_FAILED_ATTEMPTS: u32 = 5;
const LOCKOUT_SECONDS: u64 = 300;
const FACE_MATCH_THRESHOLD: f64 = 0.90;

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn hex_encode(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{:02x}", b)).collect()
}

fn hex_decode(s: &str) -> Result<Vec<u8>, &'static str> {
    let t = s.trim();
    if !t.len().is_multiple_of(2) {
        return Err("invalid hex length");
    }
    (0..t.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&t[i..i + 2], 16).map_err(|_| "invalid hex byte"))
        .collect()
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

pub fn pbkdf2_sha256(password: &[u8], salt: &[u8], iterations: u32, key_len: usize) -> Vec<u8> {
    let mut dk = Vec::with_capacity(key_len);
    let mut block_idx: u32 = 1;
    while dk.len() < key_len {
        let mut mac = <HmacSha256 as Mac>::new_from_slice(password).expect("HMAC key");
        mac.update(salt);
        mac.update(&block_idx.to_be_bytes());
        let mut u = mac.finalize().into_bytes();
        let mut t = u;
        for _ in 1..iterations {
            let mut m = <HmacSha256 as Mac>::new_from_slice(password).expect("HMAC key");
            m.update(&u);
            u = m.finalize().into_bytes();
            for (ti, ui) in t.iter_mut().zip(u.iter()) {
                *ti ^= *ui;
            }
        }
        dk.extend_from_slice(&t);
        block_idx += 1;
    }
    dk.truncate(key_len);
    dk
}

/// RFC 6238 TOTP generator (HMAC-SHA1, 6 digits, 30-second step).
pub fn generate_totp(secret: &[u8], unix_time: u64) -> String {
    let counter = unix_time / 30;
    let mut mac = <HmacSha1 as Mac>::new_from_slice(secret).expect("HMAC-SHA1 key");
    mac.update(&counter.to_be_bytes());
    let digest = mac.finalize().into_bytes();
    let offset = (digest[19] & 0x0F) as usize;
    let bin = ((digest[offset] as u32 & 0x7F) << 24)
        | ((digest[offset + 1] as u32) << 16)
        | ((digest[offset + 2] as u32) << 8)
        | (digest[offset + 3] as u32);
    format!("{:06}", bin % 1_000_000)
}

/// Verify an RFC 6238 TOTP code with ±1 time-step tolerance (90-second window).
pub fn verify_totp(secret: &[u8], code: &str, unix_time: u64) -> bool {
    let trimmed = code.trim();
    if trimmed.len() != 6 {
        return false;
    }
    for delta in [-30i64, 0, 30] {
        let ts = (unix_time as i64 + delta).max(0) as u64;
        if constant_time_eq(generate_totp(secret, ts).as_bytes(), trimmed.as_bytes()) {
            return true;
        }
    }
    false
}

#[derive(Debug, Serialize)]
pub struct AuditEvent<'a> {
    pub timestamp_unix: u64,
    pub username: &'a str,
    pub method: &'a str,
    pub outcome: &'a str,
}

pub fn append_audit_log(path: Option<&PathBuf>, username: &str, method: &str, outcome: &str) {
    if let Some(p) = path {
        let ev = AuditEvent {
            timestamp_unix: now_unix(),
            username,
            method,
            outcome,
        };
        if let Ok(line) = serde_json::to_string(&ev) {
            if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(p) {
                let _ = writeln!(f, "{}", line);
            }
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserCredential {
    pub salt_hex: String,
    pub hash_hex: String,
    pub iterations: u32,
    pub failed_attempts: u32,
    pub locked_until_unix: u64,
    #[serde(default)]
    pub face_embedding: Option<Vec<f64>>,
    #[serde(default)]
    pub fingerprint_template: Option<Vec<f64>>,
    #[serde(default)]
    pub fido_pubkey_hex: Option<String>,
    #[serde(default)]
    pub totp_secret_hex: Option<String>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct CredentialStore {
    pub users: HashMap<String, UserCredential>,
    #[serde(skip)]
    path: Option<PathBuf>,
}

impl CredentialStore {
    pub fn load(path: PathBuf) -> Self {
        let mut store = if let Ok(raw) = fs::read_to_string(&path) {
            serde_json::from_str::<CredentialStore>(&raw).unwrap_or_default()
        } else {
            CredentialStore::default()
        };
        store.path = Some(path);
        store
    }

    pub fn save(&self) -> Result<(), String> {
        if let Some(ref p) = self.path {
            if let Some(parent) = p.parent() {
                if !parent.as_os_str().is_empty() {
                    let _ = fs::create_dir_all(parent);
                }
            }
            let data = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
            fs::write(p, data).map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    pub fn add_user(&mut self, username: &str, password: &str) -> Result<(), &'static str> {
        let u = username.trim();
        if u.len() < 3 {
            return Err("Username must be at least 3 characters");
        }
        if password.len() < 8 {
            return Err("Password must be at least 8 characters");
        }
        let mut salt = [0u8; 16];
        rand::thread_rng().fill_bytes(&mut salt);
        let dk = pbkdf2_sha256(password.as_bytes(), &salt, PBKDF2_ITERS, 32);
        self.users.insert(
            u.to_string(),
            UserCredential {
                salt_hex: hex_encode(&salt),
                hash_hex: hex_encode(&dk),
                iterations: PBKDF2_ITERS,
                failed_attempts: 0,
                locked_until_unix: 0,
                face_embedding: None,
                fingerprint_template: None,
                fido_pubkey_hex: None,
                totp_secret_hex: None,
            },
        );
        Ok(())
    }

    pub fn verify_password(
        &mut self,
        username: &str,
        password: &str,
        now: u64,
    ) -> Result<(), &'static str> {
        let rec = self
            .users
            .get_mut(username)
            .ok_or("Invalid username or password")?;
        if now < rec.locked_until_unix {
            return Err("Account temporarily locked due to repeated failed attempts");
        }
        let salt = hex_decode(&rec.salt_hex).map_err(|_| "Corrupted salt record")?;
        let expected = hex_decode(&rec.hash_hex).map_err(|_| "Corrupted hash record")?;
        let actual = pbkdf2_sha256(password.as_bytes(), &salt, rec.iterations, expected.len());
        if constant_time_eq(&actual, &expected) {
            rec.failed_attempts = 0;
            rec.locked_until_unix = 0;
            Ok(())
        } else {
            rec.failed_attempts += 1;
            if rec.failed_attempts >= MAX_FAILED_ATTEMPTS {
                rec.locked_until_unix = now + LOCKOUT_SECONDS;
                rec.failed_attempts = 0;
                return Err("Account locked for 300s after 5 failed attempts");
            }
            Err("Invalid username or password")
        }
    }

    pub fn enroll_face(&mut self, username: &str, embedding: Vec<f64>) -> Result<(), &'static str> {
        if embedding.len() != 128 {
            return Err("Face embedding must be exactly 128 dimensions");
        }
        let rec = self.users.get_mut(username).ok_or("User not found")?;
        rec.face_embedding = Some(embedding);
        Ok(())
    }

    pub fn verify_face(&self, username: &str, candidate: &[f64]) -> Result<f64, &'static str> {
        let rec = self.users.get(username).ok_or("User not found")?;
        let enrolled = rec
            .face_embedding
            .as_ref()
            .ok_or("No biometric template enrolled")?;
        if candidate.len() != enrolled.len() {
            return Err("Biometric embedding dimension mismatch");
        }
        let sim = cosine_similarity(enrolled, candidate);
        if sim >= FACE_MATCH_THRESHOLD {
            Ok(sim)
        } else {
            Err("Biometric match confidence below threshold (0.90)")
        }
    }

    pub fn enroll_fingerprint(
        &mut self,
        username: &str,
        template: Vec<f64>,
    ) -> Result<(), &'static str> {
        if template.len() != 64 {
            return Err("Fingerprint template must be exactly 64 dimensions");
        }
        let rec = self.users.get_mut(username).ok_or("User not found")?;
        rec.fingerprint_template = Some(template);
        Ok(())
    }

    pub fn verify_fingerprint(
        &self,
        username: &str,
        candidate: &[f64],
    ) -> Result<f64, &'static str> {
        let rec = self.users.get(username).ok_or("User not found")?;
        let enrolled = rec
            .fingerprint_template
            .as_ref()
            .ok_or("No fingerprint template enrolled")?;
        if candidate.len() != enrolled.len() {
            return Err("Fingerprint template dimension mismatch");
        }
        let sim = cosine_similarity(enrolled, candidate);
        if sim >= 0.92 {
            Ok(sim)
        } else {
            Err("Fingerprint match confidence below threshold (0.92)")
        }
    }

    pub fn enroll_fido_key(
        &mut self,
        username: &str,
        pubkey_hex: &str,
    ) -> Result<(), &'static str> {
        let bytes = hex_decode(pubkey_hex)?;
        let arr: [u8; 32] = bytes
            .try_into()
            .map_err(|_| "Ed25519 public key must be 32 bytes")?;
        let _ = VerifyingKey::from_bytes(&arr).map_err(|_| "Invalid Ed25519 public key")?;
        let rec = self.users.get_mut(username).ok_or("User not found")?;
        rec.fido_pubkey_hex = Some(hex_encode(&arr));
        Ok(())
    }

    pub fn issue_challenge() -> [u8; 32] {
        let mut ch = [0u8; 32];
        OsRng.fill_bytes(&mut ch);
        ch
    }

    pub fn verify_fido_response(
        &self,
        username: &str,
        challenge: &[u8],
        sig_hex: &str,
    ) -> Result<(), &'static str> {
        let rec = self.users.get(username).ok_or("User not found")?;
        let pk_hex = rec
            .fido_pubkey_hex
            .as_deref()
            .ok_or("No hardware key enrolled")?;
        let pk_bytes: [u8; 32] = hex_decode(pk_hex)?
            .try_into()
            .map_err(|_| "Bad stored key")?;
        let vk = VerifyingKey::from_bytes(&pk_bytes).map_err(|_| "Bad stored Ed25519 key")?;
        let sig_bytes: [u8; 64] = hex_decode(sig_hex)?
            .try_into()
            .map_err(|_| "Signature must be 64 bytes")?;
        let sig = Signature::from_bytes(&sig_bytes);
        vk.verify(challenge, &sig)
            .map_err(|_| "FIDO2 Ed25519 signature verification failed")
    }

    pub fn enroll_totp(&mut self, username: &str) -> Result<String, &'static str> {
        let rec = self.users.get_mut(username).ok_or("User not found")?;
        let mut secret = [0u8; 20];
        OsRng.fill_bytes(&mut secret);
        let hex_s = hex_encode(&secret);
        rec.totp_secret_hex = Some(hex_s.clone());
        Ok(hex_s)
    }

    pub fn verify_user_totp(
        &self,
        username: &str,
        code: &str,
        now: u64,
    ) -> Result<(), &'static str> {
        let rec = self.users.get(username).ok_or("User not found")?;
        let sec_hex = rec
            .totp_secret_hex
            .as_deref()
            .ok_or("TOTP not enrolled for user")?;
        let sec = hex_decode(sec_hex)?;
        if verify_totp(&sec, code, now) {
            Ok(())
        } else {
            Err("Invalid TOTP 2FA code")
        }
    }
}

pub fn generate_fido_keypair() -> (SigningKey, VerifyingKey) {
    let sk = SigningKey::generate(&mut OsRng);
    let vk = sk.verifying_key();
    (sk, vk)
}

pub fn sign_fido_challenge(sk: &SigningKey, challenge: &[u8]) -> String {
    hex_encode(&sk.sign(challenge).to_bytes())
}

pub fn cosine_similarity(a: &[f64], b: &[f64]) -> f64 {
    let (mut dot, mut na, mut nb) = (0.0, 0.0, 0.0);
    for (x, y) in a.iter().zip(b.iter()) {
        dot += x * y;
        na += x * x;
        nb += y * y;
    }
    let denom = na.sqrt() * nb.sqrt();
    if denom < 1e-12 {
        0.0
    } else {
        dot / denom
    }
}

pub struct PrayerTime {
    pub name_en: &'static str,
    pub name_ar: &'static str,
    pub hour: u32,
    pub minute: u32,
}

pub struct AdhanScheduler {
    pub prayers: Vec<PrayerTime>,
    pub screen_dimmed: bool,
}

impl AdhanScheduler {
    pub fn from_location(
        lat: f64,
        lon: f64,
        tz: f64,
        year: i32,
        month: u32,
        day: u32,
        method: CalculationMethod,
    ) -> Self {
        let sched = calculate_prayer_times(lat, lon, tz, year, month, day, method, false);
        AdhanScheduler {
            prayers: vec![
                PrayerTime {
                    name_en: "Fajr",
                    name_ar: "الفجر",
                    hour: sched.fajr.0,
                    minute: sched.fajr.1,
                },
                PrayerTime {
                    name_en: "Dhuhr",
                    name_ar: "الظهر",
                    hour: sched.dhuhr.0,
                    minute: sched.dhuhr.1,
                },
                PrayerTime {
                    name_en: "Asr",
                    name_ar: "العصر",
                    hour: sched.asr.0,
                    minute: sched.asr.1,
                },
                PrayerTime {
                    name_en: "Maghrib",
                    name_ar: "المغرب",
                    hour: sched.maghrib.0,
                    minute: sched.maghrib.1,
                },
                PrayerTime {
                    name_en: "Isha",
                    name_ar: "العشاء",
                    hour: sched.isha.0,
                    minute: sched.isha.1,
                },
            ],
            screen_dimmed: false,
        }
    }

    pub fn check_prayer_proximity(&mut self, hour: u32, minute: u32) -> Option<&'static str> {
        let current = hour * 60 + minute;
        for p in &self.prayers {
            let pm = p.hour * 60 + p.minute;
            if current <= pm && (pm - current) <= 5 {
                self.screen_dimmed = true;
                return Some(p.name_ar);
            }
        }
        self.screen_dimmed = false;
        None
    }

    pub fn check_now_unix(&mut self, unix_secs: u64, tz_hours: f64) -> Option<&'static str> {
        let local_secs = (unix_secs as i64 + (tz_hours * 3600.0).round() as i64).rem_euclid(86_400);
        self.check_prayer_proximity(
            (local_secs / 3600) as u32,
            ((local_secs % 3600) / 60) as u32,
        )
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionEntry {
    pub session_id: String,
    pub username: String,
    pub session_type: String,
    pub started_unix: u64,
    pub active: bool,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct SessionRegistry {
    pub sessions: Vec<SessionEntry>,
}

impl SessionRegistry {
    pub fn load(path: &std::path::Path) -> Self {
        fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &std::path::Path) -> Result<(), String> {
        fs::write(path, serde_json::to_string_pretty(self).unwrap()).map_err(|e| e.to_string())
    }

    pub fn start_session(&mut self, username: &str, session_type: &str) -> SessionEntry {
        for s in &mut self.sessions {
            s.active = false;
        }
        let entry = SessionEntry {
            session_id: format!("sess-{}-{}", username, self.sessions.len() + 1),
            username: username.to_string(),
            session_type: session_type.to_string(),
            started_unix: now_unix(),
            active: true,
        };
        self.sessions.push(entry.clone());
        entry
    }

    pub fn switch_user(&mut self, username: &str) -> Result<String, &'static str> {
        if !self.sessions.iter().any(|s| s.username == username) {
            return Err("No active session for target user");
        }
        let mut active_id = String::new();
        for s in &mut self.sessions {
            if s.username == username {
                s.active = true;
                active_id = s.session_id.clone();
            } else {
                s.active = false;
            }
        }
        Ok(active_id)
    }

    pub fn end_session(&mut self, username: &str) -> bool {
        let before = self.sessions.len();
        self.sessions.retain(|s| s.username != username);
        self.sessions.len() < before
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct SecureBootStatus {
    pub platform: &'static str,
    pub secure_boot_enabled: Option<bool>,
    pub detail: String,
}

pub fn check_secure_boot() -> SecureBootStatus {
    #[cfg(target_os = "linux")]
    {
        let efivars = std::path::Path::new("/sys/firmware/efi/efivars");
        if !efivars.exists() {
            return SecureBootStatus {
                platform: "linux",
                secure_boot_enabled: Some(false),
                detail: "EFI efivars directory absent (legacy BIOS or container)".into(),
            };
        }
        let found = fs::read_dir(efivars).ok().and_then(|rd| {
            rd.flatten()
                .find(|e| e.file_name().to_string_lossy().starts_with("SecureBoot-"))
        });
        if let Some(entry) = found {
            if let Ok(bytes) = fs::read(entry.path()) {
                let enabled = bytes.last().copied() == Some(1);
                return SecureBootStatus {
                    platform: "linux",
                    secure_boot_enabled: Some(enabled),
                    detail: format!("Read UEFI SecureBoot efivar ({} bytes)", bytes.len()),
                };
            }
        }
        SecureBootStatus {
            platform: "linux",
            secure_boot_enabled: None,
            detail: "SecureBoot efivar not readable".into(),
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        SecureBootStatus {
            platform: std::env::consts::OS,
            secure_boot_enabled: None,
            detail: "non-efi-or-non-linux-host: UEFI efivars check applies on Linux hosts".into(),
        }
    }
}

fn civil_from_unix(unix_secs: u64) -> (i32, u32, u32) {
    let z = (unix_secs / 86_400) as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    (year as i32, m as u32, d as u32)
}

fn flag_value(args: &[String], key: &str) -> Option<String> {
    args.windows(2).find(|w| w[0] == key).map(|w| w[1].clone())
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let db_path = flag_value(&args, "--users-db")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("halaldm_users.json"));
    let audit_path = flag_value(&args, "--audit-log").map(PathBuf::from);
    let lat: f64 = flag_value(&args, "--lat")
        .and_then(|v| v.parse().ok())
        .unwrap_or(30.0444);
    let lon: f64 = flag_value(&args, "--lon")
        .and_then(|v| v.parse().ok())
        .unwrap_or(31.2357);
    let tz: f64 = flag_value(&args, "--tz")
        .and_then(|v| v.parse().ok())
        .unwrap_or(2.0);
    let method = CalculationMethod::from_name(
        flag_value(&args, "--method")
            .as_deref()
            .unwrap_or("egyptian"),
    );

    let now_ts = now_unix();
    let (year, month, day) =
        civil_from_unix((now_ts as i64 + (tz * 3600.0).round() as i64).max(0) as u64);
    let mut scheduler = AdhanScheduler::from_location(lat, lon, tz, year, month, day, method);

    let sess_path = flag_value(&args, "--sessions-db")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("halaldm_sessions.json"));

    if args.iter().any(|a| a == "--secure-boot-check") {
        println!(
            "{}",
            serde_json::to_string_pretty(&check_secure_boot()).unwrap()
        );
        return;
    }

    if let Some(user) = flag_value(&args, "--session-start") {
        let stype = flag_value(&args, "--session-type").unwrap_or_else(|| "wayland".into());
        let mut reg = SessionRegistry::load(&sess_path);
        let entry = reg.start_session(&user, &stype);
        reg.save(&sess_path).expect("save sessions");
        println!("{}", serde_json::to_string_pretty(&entry).unwrap());
        return;
    }

    if let Some(user) = flag_value(&args, "--session-switch") {
        let mut reg = SessionRegistry::load(&sess_path);
        match reg.switch_user(&user) {
            Ok(id) => {
                reg.save(&sess_path).expect("save sessions");
                println!("Switched active session to {} ({})", user, id);
            }
            Err(e) => {
                eprintln!("Error: {}", e);
                std::process::exit(1);
            }
        }
        return;
    }

    if args.iter().any(|a| a == "--session-list") {
        let reg = SessionRegistry::load(&sess_path);
        println!("{}", serde_json::to_string_pretty(&reg.sessions).unwrap());
        return;
    }

    if let Some(user) = flag_value(&args, "--session-end") {
        let mut reg = SessionRegistry::load(&sess_path);
        reg.end_session(&user);
        reg.save(&sess_path).expect("save sessions");
        println!("Ended session for {}", user);
        return;
    }

    if args.iter().any(|a| a == "--prayer-schedule") {
        println!(
            "Halal OS Astronomical Prayer Schedule ({:.4}, {:.4}, UTC{:+}):",
            lat, lon, tz
        );
        for p in &scheduler.prayers {
            println!("  {:<8} {:02}:{:02}", p.name_en, p.hour, p.minute);
        }
        return;
    }

    if let Some(username) = flag_value(&args, "--add-user") {
        let password = flag_value(&args, "--password").unwrap_or_default();
        let mut store = CredentialStore::load(db_path);
        match store.add_user(&username, &password) {
            Ok(()) => {
                store.save().expect("save store");
                append_audit_log(audit_path.as_ref(), &username, "enroll", "ok");
                println!(
                    "[halaldm] User '{}' enrolled with PBKDF2-HMAC-SHA256.",
                    username
                );
            }
            Err(e) => {
                eprintln!("[halaldm] Enrollment failed: {}", e);
                std::process::exit(1);
            }
        }
        return;
    }

    if let Some(username) = flag_value(&args, "--verify-user") {
        let password = flag_value(&args, "--password").unwrap_or_default();
        let mut store = CredentialStore::load(db_path);
        let res = store.verify_password(&username, &password, now_ts);
        let _ = store.save();
        match res {
            Ok(()) => {
                append_audit_log(audit_path.as_ref(), &username, "password", "ok");
                println!("[halaldm] Authentication succeeded for '{}'.", username);
            }
            Err(e) => {
                append_audit_log(audit_path.as_ref(), &username, "password", "denied");
                eprintln!("[halaldm] Authentication failed: {}", e);
                std::process::exit(1);
            }
        }
        return;
    }

    if let Some(username) = flag_value(&args, "--enroll-totp") {
        let mut store = CredentialStore::load(db_path);
        match store.enroll_totp(&username) {
            Ok(secret_hex) => {
                store.save().expect("save store");
                println!("{}", secret_hex);
            }
            Err(e) => {
                eprintln!("Error: {}", e);
                std::process::exit(1);
            }
        }
        return;
    }

    if let Some(username) = flag_value(&args, "--verify-totp") {
        let code = flag_value(&args, "--code").unwrap_or_default();
        let store = CredentialStore::load(db_path);
        match store.verify_user_totp(&username, &code, now_ts) {
            Ok(()) => println!("[halaldm] TOTP verified for '{}'.", username),
            Err(e) => {
                eprintln!("[halaldm] TOTP denied: {}", e);
                std::process::exit(1);
            }
        }
        return;
    }

    if let Some(username) = flag_value(&args, "--enroll-key") {
        let pub_hex = flag_value(&args, "--pubkey").unwrap_or_default();
        let mut store = CredentialStore::load(db_path);
        match store.enroll_fido_key(&username, &pub_hex) {
            Ok(()) => {
                store.save().expect("save store");
                println!("[halaldm] FIDO2 Ed25519 key enrolled for '{}'.", username);
            }
            Err(e) => {
                eprintln!("Error: {}", e);
                std::process::exit(1);
            }
        }
        return;
    }

    if args.iter().any(|a| a == "--daemon") {
        if let Some(prayer_name) = scheduler.check_now_unix(now_ts, tz) {
            println!(
                "[Adhan-Guard] Approaching prayer ({}) - dim recommended.",
                prayer_name
            );
        } else {
            println!("[Adhan-Guard] Schedule calibrated; next check pending.");
        }
        return;
    }

    println!("=== Halal OS Display Manager (halaldm v2.0 - PBKDF2 + FIDO2 + TOTP) ===");
    print!("Username: ");
    io::stdout().flush().ok();
    let mut username = String::new();
    if io::stdin().read_line(&mut username).is_err() {
        return;
    }
    print!("Password: ");
    io::stdout().flush().ok();
    let mut password = String::new();
    if io::stdin().read_line(&mut password).is_err() {
        return;
    }
    let mut store = CredentialStore::load(db_path);
    match store.verify_password(username.trim(), password.trim(), now_ts) {
        Ok(()) => {
            let _ = store.save();
            println!("Authentication succeeded for '{}'.", username.trim());
        }
        Err(e) => {
            let _ = store.save();
            eprintln!("Authentication denied: {}", e);
            std::process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn password_hash_verify_and_lockout() {
        let mut store = CredentialStore::default();
        assert!(store.add_user("ab", "short").is_err());
        store.add_user("ahmed", "StrongPass123!").unwrap();
        assert!(store
            .verify_password("ahmed", "StrongPass123!", 1000)
            .is_ok());
        for i in 0..5 {
            assert!(store.verify_password("ahmed", "Wrong!", 1001 + i).is_err());
        }
        assert!(store
            .verify_password("ahmed", "StrongPass123!", 1100)
            .is_err());
        assert!(store
            .verify_password("ahmed", "StrongPass123!", 1400)
            .is_ok());
    }

    #[test]
    fn biometric_fails_closed_and_matches_enrolled() {
        let mut store = CredentialStore::default();
        store.add_user("maryam", "SecurePassword99!").unwrap();
        let mut enrolled = vec![0.0; 128];
        enrolled[0] = 1.0;
        assert!(store.verify_face("maryam", &enrolled).is_err());
        store.enroll_face("maryam", enrolled.clone()).unwrap();
        let mut other = vec![0.0; 128];
        other[1] = 1.0;
        assert!(store.verify_face("maryam", &other).is_err());
        assert!(store.verify_face("maryam", &enrolled).is_ok());
    }

    #[test]
    fn fido2_ed25519_challenge_response() {
        let mut store = CredentialStore::default();
        store.add_user("bilal", "StrongPass99!").unwrap();
        let (sk, vk) = generate_fido_keypair();
        store
            .enroll_fido_key("bilal", &hex_encode(&vk.to_bytes()))
            .unwrap();

        let ch = CredentialStore::issue_challenge();
        let sig = sign_fido_challenge(&sk, &ch);
        assert!(store.verify_fido_response("bilal", &ch, &sig).is_ok());

        let mut bad_ch = ch;
        bad_ch[0] ^= 0xFF;
        assert!(store.verify_fido_response("bilal", &bad_ch, &sig).is_err());
    }

    #[test]
    fn rfc6238_totp_verification() {
        // RFC 6238 test secret ("12345678901234567890"), time=59 -> HOTP=94287082 -> 6-digit 287082
        let secret = b"12345678901234567890";
        assert_eq!(generate_totp(secret, 59), "287082");
        assert!(verify_totp(secret, "287082", 59));
        assert!(verify_totp(secret, "287082", 80)); // within +1 step window
        assert!(!verify_totp(secret, "000000", 59));
    }

    #[test]
    fn astronomical_scheduler_and_dimming() {
        let mut s = AdhanScheduler::from_location(
            30.0444,
            31.2357,
            2.0,
            2026,
            12,
            26,
            CalculationMethod::Egyptian,
        );
        let fajr = &s.prayers[0];
        assert!(fajr.hour == 5 && (10..=25).contains(&fajr.minute));
        let dim_min = fajr.hour * 60 + fajr.minute - 3;
        assert!(s
            .check_prayer_proximity(dim_min / 60, dim_min % 60)
            .is_some());
        assert!(s.screen_dimmed);
    }

    #[test]
    fn fingerprint_sessions_and_secure_boot() {
        let mut store = CredentialStore::default();
        store.add_user("salma", "StrongPass99!").unwrap();
        let mut fp = vec![0.0; 64];
        fp[5] = 1.0;
        assert!(store.verify_fingerprint("salma", &fp).is_err());
        store.enroll_fingerprint("salma", fp.clone()).unwrap();
        assert!(store.verify_fingerprint("salma", &fp).is_ok());

        let mut reg = SessionRegistry::default();
        reg.start_session("salma", "wayland");
        reg.start_session("ahmed", "wayland");
        assert!(reg.sessions[1].active);
        assert!(!reg.sessions[0].active);
        reg.switch_user("salma").unwrap();
        assert!(reg.sessions[0].active);
        assert!(reg.end_session("ahmed"));

        let sb = check_secure_boot();
        assert!(!sb.detail.is_empty());
    }
}
