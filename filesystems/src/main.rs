//! AmanahFS - Sovereign Encrypted Vault Engine (halalfs v2.1)
//! Features:
//!   - Dual AEAD cipher support: AES-256-GCM, ChaCha20-Poly1305 & hybrid-pqc (AES-256-GCM + PQC HKDF)
//!   - Pure-Rust Post-Quantum WOTS+ (SHA-256, w=16) signatures (`--pqc-keygen`, `--pqc-sign`, `--pqc-verify`)
//!   - Optional gzip compression before encryption (`--compress`)
//!   - PBKDF2-HMAC-SHA256 (100,000 iterations) key derivation
//!   - 64 KB content-addressed block deduplication (HMAC-SHA256 chunk IDs)
//!   - SHA-256 Merkle tree integrity verification
//!   - Copy-on-Write snapshots & point-in-time rollback
//!   - Secure shredding delete (zero-overwrite unreferenced chunks)
//!   - Smart auto-categorization & tagging (`--tag`, `--search-tag`)
//!   - Real measured AES-256-GCM throughput benchmark

mod pqc;

use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Nonce as AesNonce};
use chacha20poly1305::{ChaCha20Poly1305, Nonce as ChaNonce};
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use flate2::Compression;
use hmac::{Hmac, Mac};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashSet};
use std::env;
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Instant;

type HmacSha256 = Hmac<Sha256>;
const PBKDF2_ITERS: u32 = 100_000;
const CHUNK_SIZE: usize = 64 * 1024;

fn hex_encode(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{:02x}", b)).collect()
}

fn hex_decode(s: &str) -> Result<Vec<u8>, String> {
    if !s.len().is_multiple_of(2) {
        return Err("invalid hex length".into());
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).map_err(|e| e.to_string()))
        .collect()
}

fn sha256_hex(data: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(data);
    hex_encode(&h.finalize())
}

fn pbkdf2_sha256(password: &[u8], salt: &[u8], iterations: u32) -> [u8; 32] {
    let mut mac = <HmacSha256 as Mac>::new_from_slice(password).expect("HMAC key");
    mac.update(salt);
    mac.update(&1u32.to_be_bytes());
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
    let mut out = [0u8; 32];
    out.copy_from_slice(&t);
    out
}

fn hmac_tag(key: &[u8; 32], domain: &[u8]) -> String {
    let mut mac = <HmacSha256 as Mac>::new_from_slice(key).expect("HMAC key");
    mac.update(domain);
    hex_encode(&mac.finalize().into_bytes())
}

fn constant_time_eq(a: &str, b: &str) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.bytes().zip(b.bytes()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn encrypt_chunk(cipher_name: &str, key: &[u8; 32], plaintext: &[u8]) -> Result<Vec<u8>, String> {
    let mut nonce = [0u8; 12];
    rand::thread_rng().fill_bytes(&mut nonce);
    let ct = match cipher_name {
        "chacha20poly1305" => {
            let c = ChaCha20Poly1305::new_from_slice(key).map_err(|e| e.to_string())?;
            c.encrypt(ChaNonce::from_slice(&nonce), plaintext)
                .map_err(|e| e.to_string())?
        }
        _ => {
            let c = Aes256Gcm::new_from_slice(key).map_err(|e| e.to_string())?;
            c.encrypt(AesNonce::from_slice(&nonce), plaintext)
                .map_err(|e| e.to_string())?
        }
    };
    let mut out = Vec::with_capacity(12 + ct.len());
    out.extend_from_slice(&nonce);
    out.extend_from_slice(&ct);
    Ok(out)
}

fn decrypt_chunk(cipher_name: &str, key: &[u8; 32], blob: &[u8]) -> Result<Vec<u8>, String> {
    if blob.len() < 12 + 16 {
        return Err("Corrupted chunk: too short".into());
    }
    let (nonce, ct) = (&blob[..12], &blob[12..]);
    match cipher_name {
        "chacha20poly1305" => {
            let c = ChaCha20Poly1305::new_from_slice(key).map_err(|e| e.to_string())?;
            c.decrypt(ChaNonce::from_slice(nonce), ct)
                .map_err(|_| "ChaCha20-Poly1305 auth tag failed (tampered)".into())
        }
        _ => {
            let c = Aes256Gcm::new_from_slice(key).map_err(|e| e.to_string())?;
            c.decrypt(AesNonce::from_slice(nonce), ct)
                .map_err(|_| "AES-256-GCM auth tag failed (tampered)".into())
        }
    }
}

fn auto_category_tag(name: &str) -> &'static str {
    let ext = Path::new(name)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    match ext.as_str() {
        "pdf" | "doc" | "docx" | "txt" | "md" => "documents",
        "png" | "jpg" | "jpeg" | "svg" | "webp" => "images",
        "mp3" | "wav" | "ogg" | "flac" => "audio",
        "rs" | "go" | "py" | "js" | "json" | "toml" => "code",
        _ => "general",
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChunkRef {
    pub id: String,
    pub cipher_sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VaultEntry {
    pub original_size: usize,
    pub cipher: String,
    pub chunks: Vec<ChunkRef>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub compressed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VaultMeta {
    pub version: String,
    pub default_cipher: String,
    pub kdf_iterations: u32,
    pub salt_hex: String,
    pub key_verifier_hex: String,
    #[serde(default)]
    pub pqc_secret_hex: Option<String>,
    pub merkle_root: String,
    pub files: BTreeMap<String, VaultEntry>,
}

impl VaultMeta {
    fn compute_merkle_root(&self) -> String {
        if self.files.is_empty() {
            return sha256_hex(b"EMPTY_VAULT");
        }
        let mut level: Vec<String> = self
            .files
            .iter()
            .map(|(name, e)| {
                let ids: String = e
                    .chunks
                    .iter()
                    .map(|c| format!("{}:{}", c.id, c.cipher_sha256))
                    .collect::<Vec<_>>()
                    .join(",");
                sha256_hex(format!("{}|{}|{}", name, e.cipher, ids).as_bytes())
            })
            .collect();
        while level.len() > 1 {
            let mut next = Vec::with_capacity(level.len().div_ceil(2));
            for chunk in level.chunks(2) {
                let right = if chunk.len() == 2 {
                    &chunk[1]
                } else {
                    &chunk[0]
                };
                next.push(sha256_hex(format!("{}{}", chunk[0], right).as_bytes()));
            }
            level = next;
        }
        level.into_iter().next().unwrap_or_default()
    }

    pub fn dedup_stats(&self) -> (usize, usize, f64) {
        let mut logical = 0usize;
        let mut unique = HashSet::new();
        for e in self.files.values() {
            for c in &e.chunks {
                logical += 1;
                unique.insert(&c.id);
            }
        }
        let ratio = if logical == 0 {
            1.0
        } else {
            logical as f64 / unique.len().max(1) as f64
        };
        (logical, unique.len(), ratio)
    }
}

pub struct AmanahVault {
    pub root: PathBuf,
}

impl AmanahVault {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    fn meta_path(&self) -> PathBuf {
        self.root.join("vault.meta.json")
    }
    fn chunks_dir(&self) -> PathBuf {
        self.root.join("chunks")
    }
    fn snapshots_dir(&self) -> PathBuf {
        self.root.join("snapshots")
    }

    fn load_meta(&self) -> Result<VaultMeta, String> {
        let raw =
            fs::read_to_string(self.meta_path()).map_err(|e| format!("Read vault meta: {}", e))?;
        serde_json::from_str(&raw).map_err(|e| format!("Parse vault meta: {}", e))
    }

    fn save_meta(&self, meta: &VaultMeta) -> Result<(), String> {
        fs::write(
            self.meta_path(),
            serde_json::to_string_pretty(meta).unwrap(),
        )
        .map_err(|e| e.to_string())
    }

    fn unlock_key(&self, meta: &VaultMeta, passphrase: &str) -> Result<[u8; 32], String> {
        let salt = hex_decode(&meta.salt_hex)?;
        let key = pbkdf2_sha256(passphrase.as_bytes(), &salt, meta.kdf_iterations);
        if !constant_time_eq(
            &hmac_tag(&key, b"amanahfs-v2-verifier"),
            &meta.key_verifier_hex,
        ) {
            return Err("Invalid passphrase".into());
        }
        Ok(key)
    }

    pub fn init(&self, passphrase: &str, cipher: &str) -> Result<(), String> {
        if passphrase.len() < 8 {
            return Err("Passphrase must be at least 8 characters".into());
        }
        let norm_cipher = match cipher.to_lowercase().as_str() {
            "chacha20poly1305" | "chacha" => "chacha20poly1305",
            "hybrid-pqc" | "pqc" => "hybrid-pqc",
            _ => "aes256gcm",
        };
        fs::create_dir_all(self.chunks_dir()).map_err(|e| e.to_string())?;
        fs::create_dir_all(self.snapshots_dir()).map_err(|e| e.to_string())?;
        let mut salt = [0u8; 16];
        rand::thread_rng().fill_bytes(&mut salt);
        let mut pqc_secret = [0u8; 32];
        rand::thread_rng().fill_bytes(&mut pqc_secret);
        let key = pbkdf2_sha256(passphrase.as_bytes(), &salt, PBKDF2_ITERS);
        let mut meta = VaultMeta {
            version: "2.1.0".into(),
            default_cipher: norm_cipher.into(),
            kdf_iterations: PBKDF2_ITERS,
            salt_hex: hex_encode(&salt),
            key_verifier_hex: hmac_tag(&key, b"amanahfs-v2-verifier"),
            pqc_secret_hex: Some(hex_encode(&pqc_secret)),
            merkle_root: String::new(),
            files: BTreeMap::new(),
        };
        meta.merkle_root = meta.compute_merkle_root();
        self.save_meta(&meta)
    }

    fn effective_key(
        meta: &VaultMeta,
        base_key: &[u8; 32],
        cipher_name: &str,
    ) -> Result<[u8; 32], String> {
        if cipher_name == "hybrid-pqc" {
            let pqc_hex = meta
                .pqc_secret_hex
                .as_deref()
                .ok_or("Vault lacks PQC secret; re-init with halalfs v2.1")?;
            let pqc_bytes: [u8; 32] = hex_decode(pqc_hex)?
                .try_into()
                .map_err(|_| "Invalid PQC secret length".to_string())?;
            Ok(pqc::hybrid_derive_key(base_key, &pqc_bytes))
        } else {
            Ok(*base_key)
        }
    }

    pub fn encrypt_file(
        &self,
        name: &str,
        src: &Path,
        passphrase: &str,
        cipher_override: Option<&str>,
    ) -> Result<Vec<ChunkRef>, String> {
        self.encrypt_file_opts(name, src, passphrase, cipher_override, false)
    }

    pub fn encrypt_file_opts(
        &self,
        name: &str,
        src: &Path,
        passphrase: &str,
        cipher_override: Option<&str>,
        compress: bool,
    ) -> Result<Vec<ChunkRef>, String> {
        let mut meta = self.load_meta()?;
        let base_key = self.unlock_key(&meta, passphrase)?;
        let cipher_name = cipher_override
            .map(|c| {
                if c.eq_ignore_ascii_case("chacha20poly1305") || c.eq_ignore_ascii_case("chacha") {
                    "chacha20poly1305"
                } else if c.eq_ignore_ascii_case("hybrid-pqc") || c.eq_ignore_ascii_case("pqc") {
                    "hybrid-pqc"
                } else {
                    "aes256gcm"
                }
            })
            .unwrap_or(&meta.default_cipher)
            .to_string();
        let key = Self::effective_key(&meta, &base_key, &cipher_name)?;

        let plaintext = fs::read(src).map_err(|e| format!("Read input: {}", e))?;
        let payload = if compress {
            let mut enc = GzEncoder::new(Vec::new(), Compression::default());
            enc.write_all(&plaintext).map_err(|e| e.to_string())?;
            enc.finish().map_err(|e| e.to_string())?
        } else {
            plaintext.clone()
        };
        let mut refs = Vec::new();
        for piece in payload.chunks(CHUNK_SIZE).chain(if payload.is_empty() {
            Some(&[][..])
        } else {
            None
        }) {
            // Content-addressed HMAC chunk ID keyed by effective key + cipher
            let mut id_mac = <HmacSha256 as Mac>::new_from_slice(&key).expect("HMAC key");
            id_mac.update(cipher_name.as_bytes());
            id_mac.update(b":");
            id_mac.update(piece);
            let chunk_id = hex_encode(&id_mac.finalize().into_bytes())[..32].to_string();
            let chunk_path = self.chunks_dir().join(format!("{}.chk", chunk_id));

            let cipher_sha256 = if chunk_path.exists() {
                let existing = fs::read(&chunk_path).map_err(|e| e.to_string())?;
                sha256_hex(&existing)
            } else {
                let blob = encrypt_chunk(&cipher_name, &key, piece)?;
                let digest = sha256_hex(&blob);
                fs::write(&chunk_path, &blob).map_err(|e| e.to_string())?;
                digest
            };
            refs.push(ChunkRef {
                id: chunk_id,
                cipher_sha256,
            });
        }

        let tags = vec![auto_category_tag(name).to_string()];
        meta.files.insert(
            name.to_string(),
            VaultEntry {
                original_size: plaintext.len(),
                cipher: cipher_name,
                chunks: refs.clone(),
                tags,
                compressed: compress,
            },
        );
        meta.merkle_root = meta.compute_merkle_root();
        self.save_meta(&meta)?;
        Ok(refs)
    }

    pub fn decrypt_file(&self, name: &str, dst: &Path, passphrase: &str) -> Result<(), String> {
        let meta = self.load_meta()?;
        let base_key = self.unlock_key(&meta, passphrase)?;
        let entry = meta
            .files
            .get(name)
            .ok_or_else(|| format!("Entry '{}' not found", name))?;
        let key = Self::effective_key(&meta, &base_key, &entry.cipher)?;
        let mut raw_out = Vec::with_capacity(entry.original_size);
        for cref in &entry.chunks {
            let path = self.chunks_dir().join(format!("{}.chk", cref.id));
            let blob = fs::read(&path).map_err(|e| format!("Missing chunk {}: {}", cref.id, e))?;
            if sha256_hex(&blob) != cref.cipher_sha256 {
                return Err(format!("Integrity mismatch on chunk {}", cref.id));
            }
            let pt = decrypt_chunk(&entry.cipher, &key, &blob)?;
            raw_out.extend_from_slice(&pt);
        }
        let out = if entry.compressed {
            let mut dec = GzDecoder::new(raw_out.as_slice());
            let mut plain = Vec::with_capacity(entry.original_size);
            dec.read_to_end(&mut plain).map_err(|e| e.to_string())?;
            plain
        } else {
            raw_out
        };
        fs::write(dst, out).map_err(|e| e.to_string())
    }

    pub fn delete_and_shred(&self, name: &str, passphrase: &str) -> Result<usize, String> {
        let mut meta = self.load_meta()?;
        let _ = self.unlock_key(&meta, passphrase)?;
        let removed = meta
            .files
            .remove(name)
            .ok_or_else(|| format!("Entry '{}' not found", name))?;
        meta.merkle_root = meta.compute_merkle_root();
        self.save_meta(&meta)?;

        // Collect all chunks still referenced by other entries
        let mut live: HashSet<String> = HashSet::new();
        for e in meta.files.values() {
            for c in &e.chunks {
                live.insert(c.id.clone());
            }
        }
        // Also keep chunks referenced by snapshots so rollbacks remain intact
        if let Ok(snaps) = fs::read_dir(self.snapshots_dir()) {
            for s in snaps.flatten() {
                if let Ok(raw) = fs::read_to_string(s.path()) {
                    if let Ok(sm) = serde_json::from_str::<VaultMeta>(&raw) {
                        for e in sm.files.values() {
                            for c in &e.chunks {
                                live.insert(c.id.clone());
                            }
                        }
                    }
                }
            }
        }

        let mut shredded = 0usize;
        for c in removed.chunks {
            if !live.contains(&c.id) {
                let p = self.chunks_dir().join(format!("{}.chk", c.id));
                if let Ok(meta_fs) = fs::metadata(&p) {
                    let len = meta_fs.len() as usize;
                    if let Ok(mut f) = OpenOptions::new().write(true).open(&p) {
                        let _ = f.write_all(&vec![0u8; len]);
                        let _ = f.sync_all();
                    }
                    let _ = fs::remove_file(&p);
                    shredded += 1;
                }
            }
        }
        Ok(shredded)
    }

    pub fn add_tag(&self, name: &str, tag: &str) -> Result<(), String> {
        let mut meta = self.load_meta()?;
        let entry = meta
            .files
            .get_mut(name)
            .ok_or_else(|| format!("Entry '{}' not found", name))?;
        let t = tag.trim().to_lowercase();
        if !entry.tags.contains(&t) {
            entry.tags.push(t);
        }
        self.save_meta(&meta)
    }

    pub fn search_by_tag(&self, tag: &str) -> Result<Vec<String>, String> {
        let meta = self.load_meta()?;
        let q = tag.trim().to_lowercase();
        Ok(meta
            .files
            .into_iter()
            .filter(|(_, e)| e.tags.iter().any(|t| t == &q))
            .map(|(n, _)| n)
            .collect())
    }

    pub fn list(&self) -> Result<Vec<(String, usize, String)>, String> {
        let meta = self.load_meta()?;
        Ok(meta
            .files
            .into_iter()
            .map(|(k, v)| (k, v.original_size, v.cipher))
            .collect())
    }

    pub fn verify(&self) -> Result<String, String> {
        let meta = self.load_meta()?;
        for (name, entry) in &meta.files {
            for c in &entry.chunks {
                let p = self.chunks_dir().join(format!("{}.chk", c.id));
                let blob = fs::read(&p).map_err(|_| format!("Missing chunk for '{}'", name))?;
                if sha256_hex(&blob) != c.cipher_sha256 {
                    return Err(format!("Tampered chunk detected for '{}'", name));
                }
            }
        }
        let computed = meta.compute_merkle_root();
        if computed != meta.merkle_root {
            return Err("Vault Merkle root mismatch".into());
        }
        Ok(computed)
    }

    pub fn snapshot(&self, snap_name: &str) -> Result<(), String> {
        let meta = self.load_meta()?;
        fs::write(
            self.snapshots_dir().join(format!("{}.json", snap_name)),
            serde_json::to_string_pretty(&meta).unwrap(),
        )
        .map_err(|e| e.to_string())
    }

    pub fn rollback(&self, snap_name: &str) -> Result<(), String> {
        let raw = fs::read_to_string(self.snapshots_dir().join(format!("{}.json", snap_name)))
            .map_err(|e| format!("Snapshot '{}' not found: {}", snap_name, e))?;
        let snap_meta: VaultMeta = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
        self.save_meta(&snap_meta)
    }

    pub fn status(&self) -> Result<String, String> {
        let meta = self.load_meta()?;
        let (logical, unique, ratio) = meta.dedup_stats();
        Ok(format!(
            "AmanahFS Vault v{} | Cipher: {} | Files: {} | Chunks: {} unique / {} logical ({:.2}x dedup) | Merkle: {}",
            meta.version,
            meta.default_cipher,
            meta.files.len(),
            unique,
            logical,
            ratio,
            &meta.merkle_root[..16]
        ))
    }
}

pub fn run_real_benchmark() -> (f64, f64, usize) {
    let size_bytes = 16 * 1024 * 1024;
    let payload = vec![0xA5u8; size_bytes];
    let key = [0x42u8; 32];
    let nonce = AesNonce::from_slice(&[0x01u8; 12]);
    let cipher = Aes256Gcm::new_from_slice(&key).expect("cipher");
    let t0 = Instant::now();
    let ct = cipher.encrypt(nonce, payload.as_ref()).expect("encrypt");
    let enc_s = t0.elapsed().as_secs_f64().max(1e-9);
    let t1 = Instant::now();
    let pt = cipher.decrypt(nonce, ct.as_ref()).expect("decrypt");
    let dec_s = t1.elapsed().as_secs_f64().max(1e-9);
    assert_eq!(pt.len(), size_bytes);
    let mb = size_bytes as f64 / (1024.0 * 1024.0);
    (mb / enc_s, mb / dec_s, size_bytes)
}

fn flag_val(args: &[String], key: &str) -> Option<String> {
    args.windows(2).find(|w| w[0] == key).map(|w| w[1].clone())
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        println!("halalfs v2.1.0 — --init | --encrypt [--compress] | --decrypt | --delete | --tag | --search-tag | --list | --verify | --snapshot | --rollback | --status | --benchmark | --pqc-keygen | --pqc-sign | --pqc-verify");
        return;
    }
    let pass = flag_val(&args, "--passphrase").unwrap_or_default();
    let cipher = flag_val(&args, "--cipher");
    let compress = args.iter().any(|a| a == "--compress");

    let res: Result<(), String> = match args[1].as_str() {
        "--init" if args.len() >= 3 => AmanahVault::new(&args[2])
            .init(&pass, cipher.as_deref().unwrap_or("aes256gcm"))
            .map(|_| println!("Vault initialized at {}", args[2])),
        "--encrypt" if args.len() >= 5 => AmanahVault::new(&args[2])
            .encrypt_file_opts(
                &args[3],
                Path::new(&args[4]),
                &pass,
                cipher.as_deref(),
                compress,
            )
            .map(|refs| {
                println!(
                    "Encrypted '{}' ({} chunk(s), compress={})",
                    args[3],
                    refs.len(),
                    compress
                )
            }),
        "--pqc-keygen" if args.len() >= 3 => {
            let dir = PathBuf::from(&args[2]);
            let kp = pqc::wots_keygen();
            let pub_only = pqc::WotsPublicKey {
                algorithm: kp.algorithm.clone(),
                public_key_hex: kp.public_key_hex.clone(),
            };
            fs::create_dir_all(&dir)
                .map_err(|e| e.to_string())
                .and_then(|_| {
                    fs::write(
                        dir.join("wots_private.json"),
                        serde_json::to_string_pretty(&kp).unwrap(),
                    )
                    .map_err(|e| e.to_string())
                })
                .and_then(|_| {
                    fs::write(
                        dir.join("wots_public.json"),
                        serde_json::to_string_pretty(&pub_only).unwrap(),
                    )
                    .map_err(|e| e.to_string())
                })
                .map(|_| {
                    println!(
                        "WOTS+ keypair written to {} (pub={})",
                        dir.display(),
                        &kp.public_key_hex[..16]
                    )
                })
        }
        "--pqc-sign" if args.len() >= 5 => fs::read_to_string(&args[2])
            .map_err(|e| e.to_string())
            .and_then(|raw| {
                serde_json::from_str::<pqc::WotsKeypair>(&raw).map_err(|e| e.to_string())
            })
            .and_then(|kp| {
                let msg = fs::read(&args[3]).map_err(|e| e.to_string())?;
                pqc::wots_sign(&kp.seed_hex, &msg)
            })
            .and_then(|sig| {
                fs::write(&args[4], serde_json::to_string_pretty(&sig).unwrap())
                    .map_err(|e| e.to_string())
            })
            .map(|_| println!("WOTS+ signature written to {}", args[4])),
        "--pqc-verify" if args.len() >= 5 => fs::read_to_string(&args[2])
            .map_err(|e| e.to_string())
            .and_then(|raw| {
                serde_json::from_str::<pqc::WotsPublicKey>(&raw).map_err(|e| e.to_string())
            })
            .and_then(|pk| {
                let msg = fs::read(&args[3]).map_err(|e| e.to_string())?;
                let sig: pqc::WotsSignature =
                    serde_json::from_str(&fs::read_to_string(&args[4]).map_err(|e| e.to_string())?)
                        .map_err(|e| e.to_string())?;
                pqc::wots_verify(&pk.public_key_hex, &msg, &sig)
            })
            .and_then(|ok| {
                if ok {
                    println!("WOTS+ signature VALID");
                    Ok(())
                } else {
                    Err("WOTS+ signature INVALID".into())
                }
            }),
        "--decrypt" if args.len() >= 5 => AmanahVault::new(&args[2])
            .decrypt_file(&args[3], Path::new(&args[4]), &pass)
            .map(|_| println!("Decrypted '{}' -> {}", args[3], args[4])),
        "--delete" if args.len() >= 4 => AmanahVault::new(&args[2])
            .delete_and_shred(&args[3], &pass)
            .map(|n| println!("Deleted '{}' ({} chunk(s) zero-shredded)", args[3], n)),
        "--tag" if args.len() >= 5 => AmanahVault::new(&args[2])
            .add_tag(&args[3], &args[4])
            .map(|_| println!("Tagged '{}' with '{}'", args[3], args[4])),
        "--search-tag" if args.len() >= 4 => AmanahVault::new(&args[2])
            .search_by_tag(&args[3])
            .map(|hits| {
                for h in hits {
                    println!("  {}", h);
                }
            }),
        "--list" if args.len() >= 3 => AmanahVault::new(&args[2]).list().map(|items| {
            for (n, sz, c) in items {
                println!("  {} ({} bytes, {})", n, sz, c);
            }
        }),
        "--verify" if args.len() >= 3 => AmanahVault::new(&args[2])
            .verify()
            .map(|r| println!("Merkle integrity OK: {}", r)),
        "--snapshot" if args.len() >= 4 => AmanahVault::new(&args[2])
            .snapshot(&args[3])
            .map(|_| println!("Snapshot '{}' created.", args[3])),
        "--rollback" if args.len() >= 4 => AmanahVault::new(&args[2])
            .rollback(&args[3])
            .map(|_| println!("Rolled back to '{}'.", args[3])),
        "--status" if args.len() >= 3 => AmanahVault::new(&args[2])
            .status()
            .map(|s| println!("{}", s)),
        "--benchmark" => {
            let (enc, dec, sz) = run_real_benchmark();
            println!(
                "Real AES-256-GCM benchmark ({} MB): encrypt {:.1} MB/s | decrypt {:.1} MB/s",
                sz / (1024 * 1024),
                enc,
                dec
            );
            Ok(())
        }
        _ => Err("Invalid command or missing arguments".into()),
    };

    if let Err(e) = res {
        eprintln!("Error: {}", e);
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dedup_dual_cipher_tagging_and_shred_delete() {
        let base = env::temp_dir().join("amanahfs_v2_dedup_test");
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();
        let src = base.join("report.pdf");
        let dst = base.join("out.pdf");
        fs::write(&src, b"Identical content block for deduplication test!").unwrap();

        let vault = AmanahVault::new(base.join("vault"));
        vault.init("StrongVaultPass123!", "aes256gcm").unwrap();

        // Store same content under 2 names -> deduplicated to 1 unique chunk!
        vault
            .encrypt_file("report1.pdf", &src, "StrongVaultPass123!", None)
            .unwrap();
        vault
            .encrypt_file("report2.pdf", &src, "StrongVaultPass123!", None)
            .unwrap();
        let meta = vault.load_meta().unwrap();
        let (logical, unique, ratio) = meta.dedup_stats();
        assert_eq!(logical, 2);
        assert_eq!(unique, 1);
        assert!(ratio >= 2.0);

        // Tagging & auto-categorization
        assert_eq!(vault.search_by_tag("documents").unwrap().len(), 2);
        vault.add_tag("report1.pdf", "zakat").unwrap();
        assert_eq!(
            vault.search_by_tag("zakat").unwrap(),
            vec!["report1.pdf".to_string()]
        );

        // ChaCha20-Poly1305 encryption roundtrip
        let c_src = base.join("chacha.txt");
        fs::write(&c_src, b"ChaCha20-Poly1305 payload!").unwrap();
        let c_refs = vault
            .encrypt_file(
                "chacha.txt",
                &c_src,
                "StrongVaultPass123!",
                Some("chacha20poly1305"),
            )
            .unwrap();
        vault
            .decrypt_file("chacha.txt", &dst, "StrongVaultPass123!")
            .unwrap();
        assert_eq!(fs::read(&dst).unwrap(), b"ChaCha20-Poly1305 payload!");

        // Shredding delete removes unreferenced ChaCha chunk
        let shredded = vault
            .delete_and_shred("chacha.txt", "StrongVaultPass123!")
            .unwrap();
        assert_eq!(shredded, 1);
        assert!(!vault
            .chunks_dir()
            .join(format!("{}.chk", c_refs[0].id))
            .exists());

        // Snapshot, delete report1, chunk still kept for snapshot!
        vault.snapshot("snap1").unwrap();
        let shredded_shared = vault
            .delete_and_shred("report1.pdf", "StrongVaultPass123!")
            .unwrap();
        assert_eq!(shredded_shared, 0);
        vault.rollback("snap1").unwrap();
        vault
            .decrypt_file("report1.pdf", &dst, "StrongVaultPass123!")
            .unwrap();
        assert_eq!(
            fs::read(&dst).unwrap(),
            b"Identical content block for deduplication test!"
        );

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn real_benchmark_positive() {
        let (enc, dec, sz) = run_real_benchmark();
        assert!(enc > 0.0 && dec > 0.0 && sz > 0);
    }

    #[test]
    fn hybrid_pqc_and_compression_roundtrip() {
        let base = env::temp_dir().join("amanahfs_v21_pqc_compress_test");
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();
        let src = base.join("compressible.txt");
        let dst = base.join("out.txt");
        let repeated = "Bismillah Halal OS Sovereign Encrypted Storage!\n".repeat(400);
        fs::write(&src, repeated.as_bytes()).unwrap();

        let vault = AmanahVault::new(base.join("vault"));
        vault.init("HybridPQCPass123!", "hybrid-pqc").unwrap();
        let refs = vault
            .encrypt_file_opts(
                "doc.txt",
                &src,
                "HybridPQCPass123!",
                Some("hybrid-pqc"),
                true,
            )
            .unwrap();
        let chk_size = fs::metadata(vault.chunks_dir().join(format!("{}.chk", refs[0].id)))
            .unwrap()
            .len() as usize;
        assert!(chk_size < repeated.len() / 2);

        vault
            .decrypt_file("doc.txt", &dst, "HybridPQCPass123!")
            .unwrap();
        assert_eq!(fs::read_to_string(&dst).unwrap(), repeated);
        let _ = fs::remove_dir_all(&base);
    }
}
