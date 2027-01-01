//! Halal Package Manager (halalpkg / hpm v2.1)
//! Features:
//!   - Real `.hpkg` (tar.gz) packer & Ed25519 signing/verification
//!   - Atomic staging + snapshot + swap installation, rollback & removal
//!   - Dependency resolver (topological sort + circular & conflict detection)
//!   - File-level delta update generator & applier (`delta-create`, `delta-apply`)
//!   - Signed offline repository index (`repo-index`)
//!   - HTTPS repositories with mirrors, parallel and rate-limited downloads
//!     (`install-remote`, `update`, `schedule-install`)
//!   - `.deb`, `.flatpakref` and `.AppImage` installation (`install-external`)

mod external;
mod net;
mod repo;
mod schedule;
mod version;

use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use flate2::Compression;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use tar::{Archive, Builder};

fn hex_encode(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{:02x}", b)).collect()
}

fn hex_decode(s: &str) -> Result<Vec<u8>, String> {
    let trimmed = s.trim();
    if !trimmed.is_ascii() || !trimmed.len().is_multiple_of(2) {
        return Err("invalid hex length".into());
    }
    (0..trimmed.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&trimmed[i..i + 2], 16).map_err(|e| e.to_string()))
        .collect()
}

fn sha256_file(path: &Path) -> Result<String, String> {
    let mut f = File::open(path).map_err(|e| e.to_string())?;
    let mut h = Sha256::new();
    let mut buf = [0u8; 8192];
    loop {
        let n = f.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(hex_encode(&h.finalize()))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackageManifest {
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub depends: Vec<String>,
    #[serde(default)]
    pub conflicts: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackageSignatureFile {
    pub package_id: String,
    pub version: String,
    pub sha256: String,
    pub ed25519_sig_hex: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstalledRecord {
    pub id: String,
    pub name: String,
    pub version: String,
    pub sha256: String,
    pub install_dir: String,
    pub previous_snapshot: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeltaManifest {
    pub deleted_files: Vec<String>,
    pub updated_files: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RepoIndexEntry {
    pub file: String,
    pub sha256: String,
    pub package_id: String,
    pub version: String,
    // Fields below are left out when empty, so an index signed before they
    // existed still has the same signed bytes.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub size: u64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub depends: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub conflicts: Vec<String>,
}

fn is_zero(n: &u64) -> bool {
    *n == 0
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RepoIndex {
    pub version: String,
    pub packages: Vec<RepoIndexEntry>,
    pub signature_hex: String,
    /// Signing time, covered by `freshness_signature_hex`.
    #[serde(default)]
    pub generated_unix: u64,
    #[serde(default)]
    pub freshness_signature_hex: String,
}

/// Bytes signed to bind the signing time to the package list.
fn freshness_message(generated_unix: u64, canonical: &[u8]) -> Vec<u8> {
    format!(
        "halalpkg-index-v2\n{}\n{}",
        generated_unix,
        hex_encode(&Sha256::digest(canonical))
    )
    .into_bytes()
}

/// Package ids become directory names, so they may not contain separators or
/// look like `.` and `..`.
pub fn valid_package_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && !id.starts_with(['.', '-'])
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._+-".contains(c))
}

fn valid_version(v: &str) -> bool {
    !v.is_empty()
        && v.len() <= 64
        && !v.starts_with('.')
        && v.chars()
            .all(|c| c.is_ascii_alphanumeric() || "._+~-".contains(c))
}

fn random_hex() -> Result<String, String> {
    let mut b = [0u8; 12];
    getrandom::fill(&mut b).map_err(|e| e.to_string())?;
    Ok(hex_encode(&b))
}

/// Creates a new file that only the owner can read. Fails if the path exists,
/// including as a dangling symlink.
fn private_file(path: &Path) -> Result<File, String> {
    let mut opts = fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut opts, 0o600);
    opts.open(path)
        .map_err(|e| format!("Create {}: {}", path.display(), e))
}

/// Replaces a file in one step, so a crash leaves the old or the new content.
fn write_atomic(path: &Path, data: &[u8]) -> Result<(), String> {
    let dir = path.parent().ok_or("File has no parent directory")?;
    fs::create_dir_all(dir).map_err(|e| format!("{}: {}", dir.display(), e))?;
    let tmp = dir.join(format!(".halalpkg-{}", random_hex()?));
    let result = private_file(&tmp).and_then(|mut f| {
        f.write_all(data).map_err(|e| e.to_string())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            f.set_permissions(fs::Permissions::from_mode(0o644))
                .map_err(|e| e.to_string())?;
        }
        f.sync_all().map_err(|e| e.to_string())?;
        fs::rename(&tmp, path).map_err(|e| format!("{}: {}", path.display(), e))
    });
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

fn state_dir(root: &Path) -> PathBuf {
    root.join("var").join("lib").join("halalpkg")
}

/// Held while packages change, so two runs cannot interleave. Released when
/// the file is closed.
fn lock_root(root: &Path) -> Result<File, String> {
    let dir = state_dir(root);
    fs::create_dir_all(&dir).map_err(|e| format!("{}: {}", dir.display(), e))?;
    let file = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join("lock"))
        .map_err(|e| e.to_string())?;
    file.lock().map_err(|e| e.to_string())?;
    Ok(file)
}

/// Private directory under the package state directory, removed on drop.
/// Using it instead of `/tmp` leaves no path that another user can prepare.
pub struct WorkDir(PathBuf);

impl WorkDir {
    pub fn new(root: &Path) -> Result<Self, String> {
        let dir = state_dir(root);
        fs::create_dir_all(&dir).map_err(|e| format!("{}: {}", dir.display(), e))?;
        let path = dir.join(format!("work-{}", random_hex()?));
        create_private_dir(&path)?;
        Ok(Self(path))
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for WorkDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn create_private_dir(path: &Path) -> Result<(), String> {
    let mut b = fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut b, 0o700);
    b.create(path)
        .map_err(|e| format!("Create {}: {}", path.display(), e))
}

fn verify_bytes(key: &VerifyingKey, data: &[u8], sig_hex: &str) -> Result<(), String> {
    let sig: [u8; 64] = hex_decode(sig_hex)?
        .try_into()
        .map_err(|_| "signature must be 64 bytes".to_string())?;
    key.verify(data, &Signature::from_bytes(&sig))
        .map_err(|_| "Ed25519 signature verification failed".to_string())
}

/// Topological sort dependency resolver with cycle & conflict detection.
pub fn resolve_install_order(
    manifests: &BTreeMap<String, PackageManifest>,
    targets: &[String],
) -> Result<Vec<String>, String> {
    let mut visited = BTreeSet::new();
    let mut visiting = BTreeSet::new();
    let mut order = Vec::new();

    fn visit(
        id: &str,
        manifests: &BTreeMap<String, PackageManifest>,
        visited: &mut BTreeSet<String>,
        visiting: &mut BTreeSet<String>,
        order: &mut Vec<String>,
    ) -> Result<(), String> {
        if visited.contains(id) {
            return Ok(());
        }
        if visiting.contains(id) {
            return Err(format!("Circular dependency detected involving '{}'", id));
        }
        let m = manifests
            .get(id)
            .ok_or_else(|| format!("Missing dependency package '{}'", id))?;
        visiting.insert(id.to_string());
        for dep in &m.depends {
            visit(dep, manifests, visited, visiting, order)?;
        }
        visiting.remove(id);
        visited.insert(id.to_string());
        order.push(id.to_string());
        Ok(())
    }

    for t in targets {
        visit(t, manifests, &mut visited, &mut visiting, &mut order)?;
    }

    // Check conflicts across resolved set
    let resolved_set: BTreeSet<&str> = order.iter().map(|s| s.as_str()).collect();
    for id in &order {
        if let Some(m) = manifests.get(id) {
            for c in &m.conflicts {
                if resolved_set.contains(c.as_str()) {
                    return Err(format!("Conflict detected between '{}' and '{}'", id, c));
                }
            }
        }
    }
    Ok(order)
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<(), String> {
    fs::create_dir_all(dst).map_err(|e| e.to_string())?;
    for entry in fs::read_dir(src).map_err(|e| e.to_string())? {
        let e = entry.map_err(|err| err.to_string())?;
        let p = e.path();
        let target = dst.join(e.file_name());
        let kind = e.file_type().map_err(|err| err.to_string())?;
        if kind.is_dir() {
            copy_dir_recursive(&p, &target)?;
        } else if kind.is_file() {
            fs::copy(&p, &target).map_err(|err| err.to_string())?;
        } else {
            return Err(format!("Unexpected file type: {}", p.display()));
        }
    }
    Ok(())
}

fn read_archive_files(pkg_path: &Path) -> Result<BTreeMap<String, Vec<u8>>, String> {
    let f = File::open(pkg_path).map_err(|e| e.to_string())?;
    let mut ar = Archive::new(GzDecoder::new(f));
    let mut map = BTreeMap::new();
    for entry in ar.entries().map_err(|e| e.to_string())? {
        let mut e = entry.map_err(|err| err.to_string())?;
        if e.header().entry_type().is_file() {
            let path = e
                .path()
                .map_err(|err| err.to_string())?
                .to_string_lossy()
                .replace('\\', "/");
            let mut data = Vec::new();
            e.read_to_end(&mut data).map_err(|err| err.to_string())?;
            map.insert(path, data);
        }
    }
    Ok(map)
}

pub fn create_delta(
    v1_pkg: &Path,
    v2_pkg: &Path,
    out_delta: &Path,
) -> Result<DeltaManifest, String> {
    let f1 = read_archive_files(v1_pkg)?;
    let f2 = read_archive_files(v2_pkg)?;
    let mut deleted = Vec::new();
    let mut updated = Vec::new();
    for k in f1.keys() {
        if !f2.contains_key(k) {
            deleted.push(k.clone());
        }
    }
    let out_file = File::create(out_delta).map_err(|e| e.to_string())?;
    let gz = GzEncoder::new(out_file, Compression::default());
    let mut builder = Builder::new(gz);

    for (k, bytes) in &f2 {
        if f1.get(k) != Some(bytes) {
            updated.push(k.clone());
            let mut hdr = tar::Header::new_gnu();
            hdr.set_size(bytes.len() as u64);
            hdr.set_mode(0o644);
            hdr.set_cksum();
            builder
                .append_data(&mut hdr, format!("files/{}", k), bytes.as_slice())
                .map_err(|e| e.to_string())?;
        }
    }
    let dm = DeltaManifest {
        deleted_files: deleted,
        updated_files: updated,
    };
    let dm_json = serde_json::to_vec_pretty(&dm).unwrap();
    let mut hdr = tar::Header::new_gnu();
    hdr.set_size(dm_json.len() as u64);
    hdr.set_mode(0o644);
    hdr.set_cksum();
    builder
        .append_data(&mut hdr, "delta_manifest.json", dm_json.as_slice())
        .map_err(|e| e.to_string())?;
    builder
        .into_inner()
        .map_err(|e| e.to_string())?
        .finish()
        .map(|_| ())
        .map_err(|e| e.to_string())?;
    Ok(dm)
}

pub fn apply_delta(v1_pkg: &Path, delta_pkg: &Path, out_v2: &Path) -> Result<(), String> {
    let mut files = read_archive_files(v1_pkg)?;
    let delta_entries = read_archive_files(delta_pkg)?;
    let dm_raw = delta_entries
        .get("delta_manifest.json")
        .ok_or("Missing delta_manifest.json")?;
    let dm: DeltaManifest = serde_json::from_slice(dm_raw).map_err(|e| e.to_string())?;
    for d in &dm.deleted_files {
        files.remove(d);
    }
    for (k, v) in delta_entries {
        if let Some(rel) = k.strip_prefix("files/") {
            files.insert(rel.to_string(), v);
        }
    }
    let out_file = File::create(out_v2).map_err(|e| e.to_string())?;
    let gz = GzEncoder::new(out_file, Compression::default());
    let mut builder = Builder::new(gz);
    for (k, bytes) in files {
        let mut hdr = tar::Header::new_gnu();
        hdr.set_size(bytes.len() as u64);
        hdr.set_mode(0o644);
        hdr.set_cksum();
        builder
            .append_data(&mut hdr, k, bytes.as_slice())
            .map_err(|e| e.to_string())?;
    }
    builder
        .into_inner()
        .map_err(|e| e.to_string())?
        .finish()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

pub fn keygen(out_dir: &Path) -> Result<(PathBuf, PathBuf), String> {
    fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;
    let mut seed = [0u8; 32];
    getrandom::fill(&mut seed).map_err(|e| e.to_string())?;
    let sk = SigningKey::from_bytes(&seed);
    let vk = sk.verifying_key();
    let sk_path = out_dir.join("signing.key");
    let vk_path = out_dir.join("trusted.pub");
    let _ = fs::remove_file(&sk_path);
    private_file(&sk_path)?
        .write_all(hex_encode(&sk.to_bytes()).as_bytes())
        .map_err(|e| e.to_string())?;
    fs::write(&vk_path, hex_encode(&vk.to_bytes())).map_err(|e| e.to_string())?;
    Ok((sk_path, vk_path))
}

fn load_signing_key(path: &Path) -> Result<SigningKey, String> {
    let bytes = hex_decode(&fs::read_to_string(path).map_err(|e| e.to_string())?)?;
    let arr: [u8; 32] = bytes
        .try_into()
        .map_err(|_| "signing key must be 32 bytes".to_string())?;
    Ok(SigningKey::from_bytes(&arr))
}

fn load_verifying_key(path: &Path) -> Result<VerifyingKey, String> {
    let bytes = hex_decode(&fs::read_to_string(path).map_err(|e| e.to_string())?)?;
    let arr: [u8; 32] = bytes
        .try_into()
        .map_err(|_| "public key must be 32 bytes".to_string())?;
    VerifyingKey::from_bytes(&arr).map_err(|e| e.to_string())
}

pub fn pack(
    src_dir: &Path,
    manifest_path: &Path,
    out_hpkg: &Path,
    key_path: &Path,
) -> Result<PackageSignatureFile, String> {
    let manifest: PackageManifest =
        serde_json::from_str(&fs::read_to_string(manifest_path).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
    let sk = load_signing_key(key_path)?;
    let out_file = File::create(out_hpkg).map_err(|e| e.to_string())?;
    let gz = GzEncoder::new(out_file, Compression::default());
    let mut tb = Builder::new(gz);
    tb.append_path_with_name(manifest_path, "manifest.json")
        .map_err(|e| e.to_string())?;
    tb.append_dir_all("payload", src_dir)
        .map_err(|e| e.to_string())?;
    tb.into_inner()
        .map_err(|e| e.to_string())?
        .finish()
        .map_err(|e| e.to_string())?;

    let digest = sha256_file(out_hpkg)?;
    let sig: Signature = sk.sign(digest.as_bytes());
    let sig_file = PackageSignatureFile {
        package_id: manifest.id,
        version: manifest.version,
        sha256: digest,
        ed25519_sig_hex: hex_encode(&sig.to_bytes()),
    };
    fs::write(
        format!("{}.sig", out_hpkg.to_string_lossy()),
        serde_json::to_string_pretty(&sig_file).unwrap(),
    )
    .map_err(|e| e.to_string())?;
    Ok(sig_file)
}

pub fn verify(pkg_path: &Path, pubkey_path: &Path) -> Result<PackageSignatureFile, String> {
    let sig_path = PathBuf::from(format!("{}.sig", pkg_path.to_string_lossy()));
    let sig_meta: PackageSignatureFile =
        serde_json::from_str(&fs::read_to_string(&sig_path).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
    let vk = load_verifying_key(pubkey_path)?;
    let actual_hash = sha256_file(pkg_path)?;
    if actual_hash != sig_meta.sha256 {
        return Err("Package SHA-256 checksum mismatch".into());
    }
    verify_bytes(&vk, actual_hash.as_bytes(), &sig_meta.ed25519_sig_hex)?;
    Ok(sig_meta)
}

pub fn build_repo_index(dir: &Path, key_path: &Path) -> Result<RepoIndex, String> {
    let sk = load_signing_key(key_path)?;
    let mut pkgs = Vec::new();
    for entry in fs::read_dir(dir).map_err(|e| e.to_string())?.flatten() {
        let p = entry.path();
        if p.extension().and_then(|e| e.to_str()) == Some("hpkg") {
            let manifest = read_archive_files(&p)?
                .get("manifest.json")
                .ok_or_else(|| format!("{}: no manifest.json", p.display()))
                .and_then(|raw| {
                    serde_json::from_slice::<PackageManifest>(raw)
                        .map_err(|e| format!("{}: {}", p.display(), e))
                })?;
            pkgs.push(RepoIndexEntry {
                file: entry.file_name().to_string_lossy().to_string(),
                sha256: sha256_file(&p)?,
                package_id: manifest.id,
                version: manifest.version,
                name: manifest.name,
                size: fs::metadata(&p).map_err(|e| e.to_string())?.len(),
                depends: manifest.depends,
                conflicts: manifest.conflicts,
            });
        }
    }
    repo::sort_entries(&mut pkgs);
    let generated_unix = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_secs();
    let canonical = serde_json::to_vec(&pkgs).unwrap();
    let sig = sk.sign(&canonical);
    let idx = RepoIndex {
        version: "2.0.0".into(),
        packages: pkgs,
        signature_hex: hex_encode(&sig.to_bytes()),
        generated_unix,
        freshness_signature_hex: hex_encode(
            &sk.sign(&freshness_message(generated_unix, &canonical))
                .to_bytes(),
        ),
    };
    fs::write(
        dir.join("repo_index.json"),
        serde_json::to_string_pretty(&idx).unwrap(),
    )
    .map_err(|e| e.to_string())?;
    Ok(idx)
}

pub fn inspect_external(path: &Path) -> Result<String, String> {
    let bytes = fs::read(path).map_err(|e| e.to_string())?;
    if bytes.len() >= 11 && bytes.starts_with(b"\x7fELF") && &bytes[8..11] == b"AI\x02" {
        return Ok("format=appimage (ELF Type 2 AppImage)".into());
    }
    if bytes.starts_with(b"!<arch>\n") {
        return Ok("format=deb (valid Debian AR archive header)".into());
    }
    let text = String::from_utf8_lossy(&bytes);
    if text.contains("[Flatpak Ref]") {
        let name = text
            .lines()
            .find(|l| l.starts_with("Name="))
            .unwrap_or("Name=unknown");
        let url = text
            .lines()
            .find(|l| l.starts_with("Url="))
            .unwrap_or("Url=unknown");
        return Ok(format!("format=flatpakref | {} | {}", name, url));
    }
    Err("Unsupported external package format (expected .deb, .appimage, or .flatpakref)".into())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MirrorEntry {
    pub name: String,
    pub url: String,
    pub latency_ms: u32,
    pub healthy: bool,
    pub priority: u32,
}

pub fn select_best_mirror(mirrors: &[MirrorEntry]) -> Result<&MirrorEntry, String> {
    mirrors
        .iter()
        .filter(|m| m.healthy && m.url.starts_with("https://"))
        .min_by_key(|m| (m.priority, m.latency_ms))
        .ok_or_else(|| "No healthy HTTPS mirror available".into())
}

pub fn throttled_copy(src: &Path, dst: &Path, limit_kbps: u64) -> Result<(u64, String), String> {
    let mut input = File::open(src).map_err(|e| e.to_string())?;
    let mut output = File::create(dst).map_err(|e| e.to_string())?;
    let mut hasher = Sha256::new();
    let limiter = net::Limiter::new(limit_kbps);
    let mut buf = [0u8; 16 * 1024];
    let mut total = 0u64;
    loop {
        let n = input.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        output.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        hasher.update(&buf[..n]);
        total += n as u64;
        limiter.consume(n);
    }
    Ok((total, hex_encode(&hasher.finalize())))
}

fn db_path(root: &Path) -> PathBuf {
    state_dir(root).join("installed.json")
}

/// A missing database means nothing is installed. A damaged one is an error,
/// because treating it as empty would lose track of installed packages.
fn load_db(root: &Path) -> Result<BTreeMap<String, InstalledRecord>, String> {
    let path = db_path(root);
    match fs::read(&path) {
        Ok(raw) => {
            serde_json::from_slice(&raw).map_err(|e| format!("Corrupt {}: {}", path.display(), e))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(BTreeMap::new()),
        Err(e) => Err(format!("{}: {}", path.display(), e)),
    }
}

fn save_db(root: &Path, db: &BTreeMap<String, InstalledRecord>) -> Result<(), String> {
    let data = serde_json::to_vec_pretty(db).map_err(|e| e.to_string())?;
    write_atomic(&db_path(root), &data)
}

/// Unpacks only plain files and directories below `manifest.json` and
/// `payload/`. Links, devices, set-id bits and paths leaving the directory are
/// not part of the format, so an archive that has them is rejected.
fn unpack_strict(pkg_path: &Path, dest: &Path) -> Result<(), String> {
    const MAX_UNPACKED: u64 = 16 * 1024 * 1024 * 1024;
    let file = File::open(pkg_path).map_err(|e| e.to_string())?;
    let mut archive = Archive::new(GzDecoder::new(file));
    let mut total = 0u64;
    for entry in archive.entries().map_err(|e| e.to_string())? {
        let mut e = entry.map_err(|e| e.to_string())?;
        let path = e.path().map_err(|e| e.to_string())?.into_owned();
        let safe = path
            .components()
            .all(|c| matches!(c, Component::Normal(_) | Component::CurDir));
        let known = path == Path::new("manifest.json") || path.starts_with("payload");
        if !safe || !known {
            return Err(format!("Unsafe path in package: {}", path.display()));
        }
        let target = dest.join(&path);
        let kind = e.header().entry_type();
        if kind.is_dir() {
            fs::create_dir_all(&target).map_err(|e| e.to_string())?;
            continue;
        }
        if !kind.is_file() {
            return Err(format!("Unsupported entry in package: {}", path.display()));
        }
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut out = private_file(&target)?;
        total = total.saturating_add(e.size());
        if total > MAX_UNPACKED {
            return Err("Package is too large when unpacked".into());
        }
        std::io::copy(&mut e, &mut out).map_err(|e| e.to_string())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let exec = e.header().mode().map_err(|e| e.to_string())? & 0o111 != 0;
            let mode = if exec { 0o755 } else { 0o644 };
            out.set_permissions(fs::Permissions::from_mode(mode))
                .map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

fn move_dir(from: &Path, to: &Path) -> Result<(), String> {
    fs::rename(from, to).or_else(|_| {
        // Different filesystems: copy, then drop the source.
        copy_dir_recursive(from, to)?;
        fs::remove_dir_all(from).map_err(|e| e.to_string())
    })
}

fn snapshot_dir(root: &Path, id: &str, version: &str) -> PathBuf {
    state_dir(root).join("snapshots").join(id).join(version)
}

/// Installs a package file. The file is copied to a private directory first,
/// so what is verified is exactly what is unpacked.
pub fn install(
    pkg_path: &Path,
    root: &Path,
    pubkey_path: &Path,
) -> Result<InstalledRecord, String> {
    let _lock = lock_root(root)?;
    let work = WorkDir::new(root)?;
    let copy = work.path().join("package.hpkg");
    for suffix in ["", ".sig"] {
        let from = format!("{}{}", pkg_path.display(), suffix);
        let mut source = File::open(&from).map_err(|e| format!("{}: {}", from, e))?;
        let mut target = private_file(&PathBuf::from(format!("{}{}", copy.display(), suffix)))?;
        std::io::copy(&mut source, &mut target).map_err(|e| e.to_string())?;
    }
    install_private(&copy, root, pubkey_path)
}

/// Installs a package from a directory that only this process writes to. The
/// caller holds the lock.
fn install_private(
    pkg_path: &Path,
    root: &Path,
    pubkey_path: &Path,
) -> Result<InstalledRecord, String> {
    let sig_meta = verify(pkg_path, pubkey_path)?;
    let apps = root.join("apps");
    fs::create_dir_all(&apps).map_err(|e| e.to_string())?;
    // Staging next to the target makes the final rename atomic.
    let stage = apps.join(format!(".staging-{}", random_hex()?));
    create_private_dir(&stage)?;
    let result = install_staged(pkg_path, root, &stage, sig_meta);
    if result.is_err() {
        let _ = fs::remove_dir_all(&stage);
    }
    result
}

fn install_staged(
    pkg_path: &Path,
    root: &Path,
    stage: &Path,
    sig_meta: PackageSignatureFile,
) -> Result<InstalledRecord, String> {
    unpack_strict(pkg_path, stage)?;
    let manifest: PackageManifest = serde_json::from_str(
        &fs::read_to_string(stage.join("manifest.json")).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    if !valid_package_id(&manifest.id) || !valid_version(&manifest.version) {
        return Err("Package manifest has an invalid id or version".into());
    }
    if manifest.id != sig_meta.package_id || manifest.version != sig_meta.version {
        return Err("Package manifest does not match its signature file".into());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(stage, fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
    }

    let target = root.join("apps").join(&manifest.id);
    let mut db = load_db(root)?;
    let mut prev_snap = None;
    if target.exists() {
        let prev_ver = db
            .get(&manifest.id)
            .map(|r| r.version.clone())
            .unwrap_or_else(|| "prev".into());
        let snap = snapshot_dir(root, &manifest.id, &prev_ver);
        let _ = fs::remove_dir_all(&snap);
        if let Some(parent) = snap.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        move_dir(&target, &snap)?;
        prev_snap = Some(snap);
    }
    let rec = InstalledRecord {
        id: manifest.id.clone(),
        name: manifest.name,
        version: manifest.version,
        sha256: sig_meta.sha256,
        install_dir: target.to_string_lossy().to_string(),
        previous_snapshot: prev_snap.as_ref().map(|p| p.to_string_lossy().to_string()),
    };
    db.insert(manifest.id, rec.clone());
    let placed = fs::rename(stage, &target)
        .map_err(|e| e.to_string())
        .and_then(|_| save_db(root, &db));
    if let Err(e) = placed {
        // Put the previous version back before reporting the failure.
        let _ = fs::remove_dir_all(&target);
        if let Some(snap) = prev_snap {
            move_dir(&snap, &target).map_err(|r| format!("{}; restore failed: {}", e, r))?;
        }
        return Err(e);
    }
    Ok(rec)
}

pub fn rollback(pkg_id: &str, root: &Path) -> Result<String, String> {
    let _lock = lock_root(root)?;
    rollback_locked(pkg_id, root)
}

fn rollback_locked(pkg_id: &str, root: &Path) -> Result<String, String> {
    let mut db = load_db(root)?;
    let rec = db.get(pkg_id).cloned().ok_or("Package not installed")?;
    if !valid_package_id(pkg_id) {
        return Err("Invalid package id".into());
    }
    let snap = PathBuf::from(rec.previous_snapshot.ok_or("No snapshot available")?);
    let target = root.join("apps").join(pkg_id);
    let fresh = root
        .join("apps")
        .join(format!(".staging-{}", random_hex()?));
    copy_dir_recursive(&snap, &fresh)?;
    let old = root.join("apps").join(format!(".old-{}", random_hex()?));
    if target.exists() {
        fs::rename(&target, &old).map_err(|e| e.to_string())?;
    }
    if let Err(e) = fs::rename(&fresh, &target) {
        let _ = fs::rename(&old, &target);
        return Err(e.to_string());
    }
    let _ = fs::remove_dir_all(&old);
    let manifest: PackageManifest =
        serde_json::from_slice(&fs::read(target.join("manifest.json")).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
    let ver = manifest.version;
    db.insert(
        pkg_id.to_string(),
        InstalledRecord {
            version: ver.clone(),
            previous_snapshot: None,
            ..rec
        },
    );
    save_db(root, &db)?;
    Ok(ver)
}

pub fn remove(pkg_id: &str, root: &Path) -> Result<(), String> {
    let _lock = lock_root(root)?;
    remove_locked(pkg_id, root)
}

fn remove_locked(pkg_id: &str, root: &Path) -> Result<(), String> {
    let mut db = load_db(root)?;
    db.remove(pkg_id).ok_or("Package not installed")?;
    if !valid_package_id(pkg_id) {
        return Err("Invalid package id".into());
    }
    let target = root.join("apps").join(pkg_id);
    if target.exists() {
        fs::remove_dir_all(&target).map_err(|e| e.to_string())?;
    }
    save_db(root, &db)
}

fn flag_val(args: &[String], key: &str) -> Option<String> {
    args.windows(2).find(|w| w[0] == key).map(|w| w[1].clone())
}

fn flag_vals(args: &[String], key: &str) -> Vec<String> {
    args.windows(2)
        .filter(|w| w[0] == key)
        .map(|w| w[1].clone())
        .collect()
}

fn flag_num(args: &[String], key: &str) -> Result<Option<u64>, String> {
    flag_val(args, key)
        .map(|v| v.parse().map_err(|_| format!("{} needs a number", key)))
        .transpose()
}

fn client_from(args: &[String]) -> Result<net::Client, String> {
    net::Client::new(
        flag_num(args, "--limit-kbps")?.unwrap_or(0),
        flag_val(args, "--ca-cert").map(PathBuf::from).as_deref(),
    )
}

fn jobs_from(args: &[String]) -> Result<usize, String> {
    Ok(flag_num(args, "--jobs")?.map_or(repo::DEFAULT_JOBS, |j| j as usize))
}

/// The key that must have signed the repository: `--pubkey`, or the one
/// trusted by the target root, or the one trusted by the running system.
fn trusted_key(args: &[String], root: &Path) -> Result<PathBuf, String> {
    if let Some(p) = flag_val(args, "--pubkey") {
        return Ok(p.into());
    }
    let places = [
        root.join("etc/halalpkg/trusted.pub"),
        PathBuf::from("/etc/halalpkg/trusted.pub"),
    ];
    places.iter().find(|p| p.is_file()).cloned().ok_or_else(|| {
        format!(
            "No trusted repository key: pass --pubkey or create {}",
            places[0].display()
        )
    })
}

/// Repositories to use: the one on the command line, or the configured ones.
/// The work directory holds the keys of configured repositories.
fn repo_accesses(
    args: &[String],
    root: &Path,
    keys: &WorkDir,
) -> Result<Vec<repo::RepoAccess>, String> {
    let mut urls = flag_vals(args, "--repo");
    if let Some(file) = flag_val(args, "--mirrors") {
        urls.extend(repo::read_mirror_file(Path::new(&file))?);
    }
    if !urls.is_empty() {
        return Ok(vec![repo::RepoAccess {
            urls: repo::unique_urls(urls)?,
            pubkey: trusted_key(args, root)?,
            client: client_from(args)?,
            jobs: jobs_from(args)?,
        }]);
    }
    let repos = repo::load_repos(root)?;
    if repos.is_empty() {
        return Err("No repository: pass --repo URL or configure one with repo-add".into());
    }
    repos
        .into_iter()
        .enumerate()
        .map(|(n, r)| {
            let pubkey = keys.path().join(format!("{}.pub", n));
            private_file(&pubkey)?
                .write_all(r.pubkey_hex.as_bytes())
                .map_err(|e| e.to_string())?;
            let mut urls = vec![r.url];
            urls.extend(r.mirrors);
            Ok(repo::RepoAccess {
                urls: repo::unique_urls(urls)?,
                pubkey,
                client: client_from(args)?,
                jobs: jobs_from(args)?,
            })
        })
        .collect()
}

fn print_json<T: Serialize>(value: &T) -> Result<(), String> {
    println!(
        "{}",
        serde_json::to_string_pretty(value).map_err(|e| e.to_string())?
    );
    Ok(())
}

/// Commands that talk to repositories or install foreign formats. Returns
/// `None` for any other command.
fn run_online(args: &[String], root: &Path, json: bool) -> Option<Result<(), String>> {
    // An option is never a package id or a file name.
    let arg = |i: usize, what: &str| -> Result<String, String> {
        args.get(i)
            .filter(|a| !a.starts_with("--"))
            .cloned()
            .ok_or_else(|| format!("Missing {}", what))
    };
    let run = || -> Result<(), String> {
        match args[1].as_str() {
            "install-remote" => {
                let id = arg(2, "package id")?;
                let keys = WorkDir::new(root)?;
                let accesses = repo_accesses(args, root, &keys)?;
                let access = match accesses.as_slice() {
                    [only] => only,
                    many => repo::repo_providing(many, root, &id)?,
                };
                let report = repo::install_remote(access, &id, root)?;
                if json {
                    return print_json(&report);
                }
                if report.already_installed {
                    println!("{} v{} is already installed", report.id, report.version);
                }
                for p in &report.packages {
                    println!(
                        "Installed {} v{} ({} bytes from {})",
                        p.id, p.version, p.bytes, p.mirror
                    );
                }
                Ok(())
            }
            "update" => {
                let check = args.iter().any(|a| a == "--check");
                let keys = WorkDir::new(root)?;
                let mut reports = Vec::new();
                for access in repo_accesses(args, root, &keys)? {
                    reports.push(repo::update(&access, root, check)?);
                }
                if json {
                    let merged = repo::UpdateReport {
                        ok: true,
                        action: "update",
                        applied: !check,
                        updates: reports.iter().flat_map(|r| r.updates.clone()).collect(),
                        packages: reports.into_iter().flat_map(|r| r.packages).collect(),
                    };
                    return print_json(&merged);
                }
                let updates: Vec<_> = reports.iter().flat_map(|r| &r.updates).collect();
                if updates.is_empty() {
                    println!("Everything is up to date");
                }
                for u in updates {
                    let verb = if check { "Available" } else { "Updated" };
                    println!("{} {}: {} -> {}", verb, u.id, u.installed, u.available);
                }
                Ok(())
            }
            "search-remote" => {
                let query = arg(2, "search text")?;
                let keys = WorkDir::new(root)?;
                let mut found = Vec::new();
                for access in repo_accesses(args, root, &keys)? {
                    found.extend(repo::search_remote(&access, root, &query)?);
                }
                if json {
                    return print_json(&found);
                }
                for e in found {
                    println!("  {} v{} — {}", e.package_id, e.version, e.name);
                }
                Ok(())
            }
            "mirror-probe" => {
                let keys = WorkDir::new(root)?;
                let mut all = Vec::new();
                for access in repo_accesses(args, root, &keys)? {
                    all.extend(repo::probe_mirrors(&access)?);
                }
                if json {
                    print_json(&all)?;
                } else {
                    for m in &all {
                        let state = m.error.as_deref().unwrap_or("ok");
                        println!("  {} {} ms: {}", m.url, m.latency_ms, state);
                    }
                }
                if all.iter().any(|m| m.healthy) {
                    Ok(())
                } else {
                    Err("No healthy mirror".into())
                }
            }
            "repo-add" => {
                let (name, url) = (arg(2, "repository name")?, arg(3, "repository URL")?);
                let mut urls = vec![url];
                urls.extend(flag_vals(args, "--mirror"));
                let key = flag_val(args, "--pubkey").ok_or("Missing --pubkey")?;
                let c = repo::add_repo(root, &name, &urls, Path::new(&key))?;
                println!("Added repository {} ({})", c.name, c.url);
                Ok(())
            }
            "repo-remove" => {
                let name = arg(2, "repository name")?;
                repo::remove_repo(root, &name)?;
                println!("Removed repository {}", name);
                Ok(())
            }
            "repo-list" => {
                let repos = repo::load_repos(root)?;
                if json {
                    return print_json(&repos);
                }
                for r in repos {
                    println!("  {} {} ({} mirror(s))", r.name, r.url, r.mirrors.len());
                }
                Ok(())
            }
            "schedule-install" => {
                let binary = match flag_val(args, "--binary") {
                    Some(b) => b,
                    None => env::current_exe()
                        .map_err(|e| e.to_string())?
                        .to_string_lossy()
                        .to_string(),
                };
                let paths = schedule::install(
                    root,
                    &schedule::ScheduleOptions {
                        calendar: flag_val(args, "--calendar").unwrap_or_else(|| "daily".into()),
                        target_root: flag_val(args, "--target-root").unwrap_or_else(|| "/".into()),
                        limit_kbps: flag_num(args, "--limit-kbps")?.unwrap_or(0),
                        binary,
                    },
                )?;
                for p in paths {
                    println!("Wrote {}", p.display());
                }
                Ok(())
            }
            "schedule-remove" => {
                schedule::remove(root)?;
                println!("Removed the update schedule");
                Ok(())
            }
            "install-external" => {
                let source = arg(2, "file or URL")?;
                let sha256 = flag_val(args, "--sha256")
                    .ok_or("Missing --sha256: get it from the publisher of the file")?;
                let name = flag_val(args, "--name");
                let record = external::install(
                    &source,
                    &external::ExternalOptions {
                        root,
                        sha256: &sha256,
                        name: name.as_deref(),
                        user: args.iter().any(|a| a == "--user"),
                        client: &client_from(args)?,
                    },
                )?;
                if json {
                    let mut value = serde_json::to_value(&record).map_err(|e| e.to_string())?;
                    value["ok"] = true.into();
                    value["action"] = "install-external".into();
                    return print_json(&value);
                }
                println!("Installed {} ({:?})", record.name, record.format);
                Ok(())
            }
            "remove-external" => {
                let name = arg(2, "application name")?;
                external::remove(&name, root)?;
                println!("Removed {}", name);
                Ok(())
            }
            "list-external" => {
                let all: Vec<_> = external::load(root)?.into_values().collect();
                if json {
                    return print_json(&all);
                }
                for r in all {
                    println!("  {} v{} ({:?})", r.name, r.version, r.format);
                }
                Ok(())
            }
            _ => unreachable!("filtered below"),
        }
    };
    const COMMANDS: &[&str] = &[
        "install-remote",
        "update",
        "search-remote",
        "mirror-probe",
        "repo-add",
        "repo-remove",
        "repo-list",
        "schedule-install",
        "schedule-remove",
        "install-external",
        "remove-external",
        "list-external",
    ];
    COMMANDS.contains(&args[1].as_str()).then(run)
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        println!("halalpkg v2.1.0 — keygen | pack | verify | install | rollback | remove | delta-create | delta-apply | repo-index | inspect-external | list | search | select-mirror | transfer\n  repositories: install-remote | update [--check] | search-remote | mirror-probe | repo-add | repo-remove | repo-list\n                (--repo URL ... --mirrors FILE --pubkey KEY --ca-cert PEM --limit-kbps N --jobs N --root DIR --json)\n  schedule:     schedule-install [--calendar EXPR] | schedule-remove\n  other formats: install-external FILE|URL --sha256 HEX [--name N] [--user] | remove-external | list-external");
        return;
    }
    let root = PathBuf::from(flag_val(&args, "--root").unwrap_or_else(|| "halalpkg_root".into()));
    let json = args.iter().any(|a| a == "--json");
    if let Some(result) = run_online(&args, &root, json) {
        if let Err(e) = result {
            if json {
                // The error is part of the machine-readable result.
                println!(
                    "{}",
                    serde_json::json!({ "ok": false, "action": args[1], "error": e })
                );
            }
            eprintln!("Error: {}", e);
            std::process::exit(1);
        }
        return;
    }
    let res: Result<(), String> = match args[1].as_str() {
        "keygen" if args.len() >= 3 => keygen(Path::new(&args[2]))
            .map(|(sk, vk)| println!("Keys: {} , {}", sk.display(), vk.display())),
        "pack" if args.len() >= 5 => flag_val(&args, "--key")
            .ok_or_else(|| "Missing --key".into())
            .and_then(|k| {
                pack(
                    Path::new(&args[2]),
                    Path::new(&args[3]),
                    Path::new(&args[4]),
                    Path::new(&k),
                )
            })
            .map(|m| println!("Packed {} v{}", m.package_id, m.version)),
        "verify" if args.len() >= 3 => flag_val(&args, "--pubkey")
            .ok_or_else(|| "Missing --pubkey".into())
            .and_then(|pk| verify(Path::new(&args[2]), Path::new(&pk)))
            .map(|m| println!("Verified {} v{}", m.package_id, m.version)),
        "install" if args.len() >= 3 => flag_val(&args, "--pubkey")
            .ok_or_else(|| "Missing --pubkey".into())
            .and_then(|pk| install(Path::new(&args[2]), &root, Path::new(&pk)))
            .map(|r| println!("Installed {} v{}", r.id, r.version)),
        "rollback" if args.len() >= 3 => {
            rollback(&args[2], &root).map(|v| println!("Rolled back {} to {}", args[2], v))
        }
        "remove" | "uninstall" if args.len() >= 3 => {
            remove(&args[2], &root).map(|_| println!("Removed {}", args[2]))
        }
        "delta-create" if args.len() >= 5 => create_delta(
            Path::new(&args[2]),
            Path::new(&args[3]),
            Path::new(&args[4]),
        )
        .map(|dm| {
            println!(
                "Delta created: {} updated, {} deleted",
                dm.updated_files.len(),
                dm.deleted_files.len()
            )
        }),
        "delta-apply" if args.len() >= 5 => apply_delta(
            Path::new(&args[2]),
            Path::new(&args[3]),
            Path::new(&args[4]),
        )
        .map(|_| println!("Delta applied -> {}", args[4])),
        "repo-index" if args.len() >= 3 => flag_val(&args, "--key")
            .ok_or_else(|| "Missing --key".into())
            .and_then(|k| build_repo_index(Path::new(&args[2]), Path::new(&k)))
            .map(|i| println!("Signed repo index with {} package(s)", i.packages.len())),
        "inspect-external" if args.len() >= 3 => {
            inspect_external(Path::new(&args[2])).map(|s| println!("{}", s))
        }
        "select-mirror" if args.len() >= 3 => fs::read_to_string(&args[2])
            .map_err(|e| e.to_string())
            .and_then(|raw| {
                serde_json::from_str::<Vec<MirrorEntry>>(&raw).map_err(|e| e.to_string())
            })
            .and_then(|list| {
                select_best_mirror(&list).map(|m| {
                    println!("{}", serde_json::to_string_pretty(m).unwrap());
                })
            }),
        "transfer" if args.len() >= 4 => {
            let limit: u64 = flag_val(&args, "--limit-kbps")
                .and_then(|v| v.parse().ok())
                .unwrap_or(0);
            throttled_copy(Path::new(&args[2]), Path::new(&args[3]), limit)
                .map(|(n, h)| println!("Transferred {} byte(s) sha256={}", n, h))
        }
        "list" if json => {
            load_db(&root).and_then(|db| print_json(&db.into_values().collect::<Vec<_>>()))
        }
        "list" | "search" => load_db(&root).map(|db| {
            let q = match args[1].as_str() {
                "search" => args.get(2).map(|s| s.to_lowercase()).unwrap_or_default(),
                _ => String::new(),
            };
            for r in db.values() {
                if r.id.to_lowercase().contains(&q) || r.name.to_lowercase().contains(&q) {
                    println!("  {} v{} — {}", r.id, r.version, r.name);
                }
            }
        }),
        _ => Err("Invalid command".into()),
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
    fn dependency_resolver_topo_cycle_and_conflict() {
        let mut db = BTreeMap::new();
        db.insert(
            "a".into(),
            PackageManifest {
                id: "a".into(),
                name: "A".into(),
                version: "1".into(),
                category: "".into(),
                description: "".into(),
                depends: vec!["b".into()],
                conflicts: vec![],
            },
        );
        db.insert(
            "b".into(),
            PackageManifest {
                id: "b".into(),
                name: "B".into(),
                version: "1".into(),
                category: "".into(),
                description: "".into(),
                depends: vec![],
                conflicts: vec![],
            },
        );
        let order = resolve_install_order(&db, &["a".into()]).unwrap();
        assert_eq!(order, vec!["b".to_string(), "a".to_string()]);

        db.insert(
            "c".into(),
            PackageManifest {
                id: "c".into(),
                name: "C".into(),
                version: "1".into(),
                category: "".into(),
                description: "".into(),
                depends: vec!["d".into()],
                conflicts: vec![],
            },
        );
        db.insert(
            "d".into(),
            PackageManifest {
                id: "d".into(),
                name: "D".into(),
                version: "1".into(),
                category: "".into(),
                description: "".into(),
                depends: vec!["c".into()],
                conflicts: vec![],
            },
        );
        assert!(resolve_install_order(&db, &["c".into()]).is_err());

        db.insert(
            "x".into(),
            PackageManifest {
                id: "x".into(),
                name: "X".into(),
                version: "1".into(),
                category: "".into(),
                description: "".into(),
                depends: vec![],
                conflicts: vec!["b".into()],
            },
        );
        assert!(resolve_install_order(&db, &["a".into(), "x".into()]).is_err());
    }

    #[test]
    fn delta_update_repo_index_and_external_inspector() {
        let base = env::temp_dir().join("halalpkg_v2_delta_test");
        let _ = fs::remove_dir_all(&base);
        let (keys, s1, s2, root) = (
            base.join("k"),
            base.join("s1"),
            base.join("s2"),
            base.join("r"),
        );
        fs::create_dir_all(&s1).unwrap();
        fs::create_dir_all(&s2).unwrap();
        fs::write(s1.join("same.txt"), "SAME").unwrap();
        fs::write(s1.join("old.txt"), "OLD").unwrap();
        fs::write(s2.join("same.txt"), "SAME").unwrap();
        fs::write(s2.join("new.txt"), "NEW").unwrap();
        let (m1, m2) = (base.join("m1.json"), base.join("m2.json"));
        fs::write(&m1, r#"{"id":"d","name":"D","version":"1.0.0"}"#).unwrap();
        fs::write(&m2, r#"{"id":"d","name":"D","version":"2.0.0"}"#).unwrap();
        let (sk, pk) = keygen(&keys).unwrap();
        let (p1, p2, delta, patched) = (
            base.join("d1.hpkg"),
            base.join("d2.hpkg"),
            base.join("d.hdelta"),
            base.join("d_patched.hpkg"),
        );
        pack(&s1, &m1, &p1, &sk).unwrap();
        pack(&s2, &m2, &p2, &sk).unwrap();

        let dm = create_delta(&p1, &p2, &delta).unwrap();
        assert!(dm.deleted_files.contains(&"payload/old.txt".to_string()));
        assert!(dm.updated_files.contains(&"payload/new.txt".to_string()));

        apply_delta(&p1, &delta, &patched).unwrap();
        let patched_files = read_archive_files(&patched).unwrap();
        assert!(!patched_files.contains_key("payload/old.txt"));
        assert_eq!(patched_files.get("payload/new.txt").unwrap(), b"NEW");
        assert_eq!(patched_files.get("payload/same.txt").unwrap(), b"SAME");

        let idx = build_repo_index(&base, &sk).unwrap();
        assert!(idx.packages.len() >= 2);

        let flat = base.join("app.flatpakref");
        fs::write(
            &flat,
            "[Flatpak Ref]\nName=org.halalos.Quran\nUrl=https://repo.halalos.org\n",
        )
        .unwrap();
        assert!(inspect_external(&flat)
            .unwrap()
            .contains("org.halalos.Quran"));

        // Install & rollback smoke check
        let rec = install(&p1, &root, &pk).unwrap();
        assert_eq!(rec.version, "1.0.0");
        install(&p2, &root, &pk).unwrap();
        assert_eq!(rollback("d", &root).unwrap(), "1.0.0");
        remove("d", &root).unwrap();

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn appimage_mirror_selection_and_throttled_copy() {
        let base = env::temp_dir().join("halalpkg_v21_extras_test");
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();

        let appimg = base.join("tool.AppImage");
        let mut hdr = b"\x7fELF\x02\x01\x01\x00AI\x02\x00\x00\x00\x00\x00".to_vec();
        hdr.extend_from_slice(b"payload");
        fs::write(&appimg, &hdr).unwrap();
        assert!(inspect_external(&appimg).unwrap().contains("appimage"));

        let mirrors = vec![
            MirrorEntry {
                name: "insecure".into(),
                url: "http://fast.example".into(),
                latency_ms: 5,
                healthy: true,
                priority: 1,
            },
            MirrorEntry {
                name: "down".into(),
                url: "https://down.example".into(),
                latency_ms: 2,
                healthy: false,
                priority: 1,
            },
            MirrorEntry {
                name: "cairo".into(),
                url: "https://cairo.halalos.org".into(),
                latency_ms: 18,
                healthy: true,
                priority: 1,
            },
            MirrorEntry {
                name: "frankfurt".into(),
                url: "https://de.halalos.org".into(),
                latency_ms: 42,
                healthy: true,
                priority: 1,
            },
        ];
        assert_eq!(select_best_mirror(&mirrors).unwrap().name, "cairo");

        let dst = base.join("copied.AppImage");
        let (bytes, sha) = throttled_copy(&appimg, &dst, 0).unwrap();
        assert_eq!(bytes, hdr.len() as u64);
        assert_eq!(sha.len(), 64);
        assert_eq!(fs::read(&dst).unwrap(), hdr);
        let _ = fs::remove_dir_all(&base);
    }
}
