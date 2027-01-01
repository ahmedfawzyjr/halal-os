//! Package repositories: signed index, mirrors, parallel downloads, remote
//! installation and updates.

use crate::net::{check_url, Client};
use crate::version::{compare, is_newer};
use crate::{
    hex_encode, install_private, lock_root, state_dir, valid_package_id, verify_bytes,
    write_atomic, InstalledRecord, MirrorEntry, PackageManifest, RepoIndex, RepoIndexEntry,
    WorkDir,
};
use ed25519_dalek::VerifyingKey;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::Instant;

const MAX_INDEX_BYTES: u64 = 64 * 1024 * 1024;
const MAX_PACKAGE_BYTES: u64 = 8 * 1024 * 1024 * 1024;
const MAX_SIGNATURE_BYTES: u64 = 64 * 1024;
pub const DEFAULT_JOBS: usize = 4;
const MAX_JOBS: usize = 16;

/// Everything a command needs to reach one repository.
pub struct RepoAccess {
    pub urls: Vec<String>,
    pub pubkey: PathBuf,
    pub client: Client,
    pub jobs: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct InstalledPackage {
    pub id: String,
    pub version: String,
    pub previous_version: Option<String>,
    pub sha256: String,
    pub install_dir: String,
    pub bytes: u64,
    pub mirror: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct RemoteReport {
    pub ok: bool,
    pub action: &'static str,
    pub id: String,
    pub version: String,
    pub already_installed: bool,
    pub install_dir: String,
    /// Packages changed by this run, dependencies first.
    pub packages: Vec<InstalledPackage>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AvailableUpdate {
    pub id: String,
    pub installed: String,
    pub available: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct UpdateReport {
    pub ok: bool,
    pub action: &'static str,
    pub applied: bool,
    pub updates: Vec<AvailableUpdate>,
    pub packages: Vec<InstalledPackage>,
}

/// Measured state of one mirror.
#[derive(Debug, Clone, Serialize)]
pub struct MirrorProbe {
    pub url: String,
    pub healthy: bool,
    pub latency_ms: u64,
    pub generated_unix: u64,
    pub error: Option<String>,
}

struct Mirror {
    url: String,
    priority: usize,
    latency_ms: u64,
    index: RepoIndex,
}

/// A configured repository, kept in `etc/halalpkg/repos.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RepoConfig {
    pub name: String,
    pub url: String,
    #[serde(default)]
    pub mirrors: Vec<String>,
    pub pubkey_hex: String,
}

fn join_url(base: &str, file: &str) -> String {
    format!("{}/{}", base.trim_end_matches('/'), file)
}

/// The index names files, and those names become URL parts, so they must be
/// plain file names.
fn valid_file_name(name: &str) -> bool {
    name.ends_with(".hpkg")
        && !name.starts_with('.')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._+-".contains(c))
}

/// Checks the signature and that every entry is safe to act on.
pub fn verify_index(raw: &[u8], key: &VerifyingKey) -> Result<RepoIndex, String> {
    let index: RepoIndex =
        serde_json::from_slice(raw).map_err(|e| format!("Invalid repository index: {}", e))?;
    let canonical = serde_json::to_vec(&index.packages).map_err(|e| e.to_string())?;
    verify_bytes(key, &canonical, &index.signature_hex)
        .map_err(|_| "Repository index signature is not valid".to_string())?;
    if index.generated_unix > 0 {
        verify_bytes(
            key,
            &crate::freshness_message(index.generated_unix, &canonical),
            &index.freshness_signature_hex,
        )
        .map_err(|_| "Repository index date signature is not valid".to_string())?;
    }
    for p in &index.packages {
        if !valid_file_name(&p.file) || !valid_package_id(&p.package_id) {
            return Err(format!("Repository index has an unsafe entry '{}'", p.file));
        }
    }
    Ok(index)
}

fn probe_all(
    access: &RepoAccess,
    key: &VerifyingKey,
) -> Vec<(String, u64, Result<RepoIndex, String>)> {
    std::thread::scope(|s| {
        let threads: Vec<_> = access
            .urls
            .iter()
            .map(|url| {
                s.spawn(move || {
                    let started = Instant::now();
                    let index = access
                        .client
                        .fetch_bytes(&join_url(url, "repo_index.json"), MAX_INDEX_BYTES)
                        .and_then(|raw| verify_index(&raw, key));
                    (url.clone(), started.elapsed().as_millis() as u64, index)
                })
            })
            .collect();
        threads
            .into_iter()
            .filter_map(|t| t.join().ok())
            .collect::<Vec<_>>()
    })
}

/// Contacts every mirror and reports measured latency and index validity.
pub fn probe_mirrors(access: &RepoAccess) -> Result<Vec<MirrorProbe>, String> {
    let key = crate::load_verifying_key(&access.pubkey)?;
    let mut out: Vec<MirrorProbe> = probe_all(access, &key)
        .into_iter()
        .map(|(url, latency_ms, index)| MirrorProbe {
            url,
            latency_ms,
            healthy: index.is_ok(),
            generated_unix: index.as_ref().map_or(0, |i| i.generated_unix),
            error: index.err(),
        })
        .collect();
    out.sort_by_key(|m| (!m.healthy, u64::MAX - m.generated_unix, m.latency_ms));
    Ok(out)
}

fn seen_path(root: &Path) -> PathBuf {
    state_dir(root).join("repo_seen.json")
}

/// Refuses an index older than one already accepted from the same signer, so a
/// mirror cannot hide security updates by replaying an old signed index.
fn check_replay(root: &Path, key: &VerifyingKey, url: &str, generated: u64) -> Result<(), String> {
    let path = seen_path(root);
    let mut seen: BTreeMap<String, u64> = match fs::read(&path) {
        Ok(raw) => serde_json::from_slice(&raw)
            .map_err(|e| format!("Corrupt {}: {}", path.display(), e))?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => BTreeMap::new(),
        Err(e) => return Err(e.to_string()),
    };
    let id = format!("{} {}", hex_encode(key.as_bytes()), url);
    let last = seen.get(&id).copied().unwrap_or(0);
    if generated < last {
        return Err(format!(
            "Repository index is older ({}) than one already accepted ({})",
            generated, last
        ));
    }
    if generated > last {
        seen.insert(id, generated);
        let data = serde_json::to_vec_pretty(&seen).map_err(|e| e.to_string())?;
        write_atomic(&path, &data)?;
    }
    Ok(())
}

/// Healthy mirrors, the best first: newest index, then lowest latency.
fn ranked_mirrors(
    access: &RepoAccess,
    root: &Path,
    key: &VerifyingKey,
) -> Result<Vec<Mirror>, String> {
    let primary = access.urls.first().ok_or("No repository URL given")?;
    let mut errors = Vec::new();
    let mut mirrors = Vec::new();
    for (priority, (url, latency_ms, index)) in probe_all(access, key).into_iter().enumerate() {
        match index {
            Ok(index) => mirrors.push(Mirror {
                url,
                priority,
                latency_ms,
                index,
            }),
            Err(e) => errors.push(format!("{}: {}", url, e)),
        }
    }
    mirrors.sort_by_key(|m| {
        (
            u64::MAX - m.index.generated_unix,
            m.latency_ms / 50,
            m.priority,
        )
    });
    let best = mirrors
        .first()
        .ok_or_else(|| format!("No usable repository mirror. {}", errors.join("; ")))?;
    check_replay(root, key, primary, best.index.generated_unix)?;
    Ok(mirrors)
}

/// Highest version of each package in the index.
fn newest_entries(index: &RepoIndex) -> BTreeMap<String, RepoIndexEntry> {
    let mut best: BTreeMap<String, RepoIndexEntry> = BTreeMap::new();
    for p in &index.packages {
        let newer = best
            .get(&p.package_id)
            .is_none_or(|b| is_newer(&p.version, &b.version));
        if newer {
            best.insert(p.package_id.clone(), p.clone());
        }
    }
    best
}

fn as_manifests(entries: &BTreeMap<String, RepoIndexEntry>) -> BTreeMap<String, PackageManifest> {
    entries
        .iter()
        .map(|(id, e)| {
            let manifest = PackageManifest {
                id: id.clone(),
                name: e.name.clone(),
                version: e.version.clone(),
                category: String::new(),
                description: String::new(),
                depends: e.depends.clone(),
                conflicts: e.conflicts.clone(),
            };
            (id.clone(), manifest)
        })
        .collect()
}

struct Download {
    entry: RepoIndexEntry,
    path: PathBuf,
    bytes: u64,
    mirror: String,
}

/// Fetches one package and its signature, moving on to the next mirror after
/// any failure, including a wrong checksum.
fn download_one(
    access: &RepoAccess,
    mirrors: &[Mirror],
    entry: &RepoIndexEntry,
    dir: &Path,
) -> Result<Download, String> {
    let max = if entry.size > 0 {
        entry.size
    } else {
        MAX_PACKAGE_BYTES
    };
    let mut errors = Vec::new();
    for (n, mirror) in mirrors.iter().enumerate() {
        // A mirror with an older index may still hold this exact file.
        let path = dir.join(format!("{}-{}", n, entry.file));
        let sig = PathBuf::from(format!("{}.sig", path.display()));
        let attempt = access
            .client
            .fetch_file(&join_url(&mirror.url, &entry.file), &path, max)
            .and_then(|(bytes, sha)| {
                if sha != entry.sha256 {
                    return Err("SHA-256 does not match the signed index".into());
                }
                access.client.fetch_file(
                    &join_url(&mirror.url, &format!("{}.sig", entry.file)),
                    &sig,
                    MAX_SIGNATURE_BYTES,
                )?;
                let meta = crate::verify(&path, &access.pubkey)?;
                if meta.package_id != entry.package_id || meta.version != entry.version {
                    return Err("package signature is for another package".into());
                }
                Ok(bytes)
            });
        match attempt {
            Ok(bytes) => {
                return Ok(Download {
                    entry: entry.clone(),
                    path,
                    bytes,
                    mirror: mirror.url.clone(),
                })
            }
            Err(e) => {
                let _ = fs::remove_file(&path);
                let _ = fs::remove_file(&sig);
                errors.push(format!("{}: {}", mirror.url, e));
            }
        }
    }
    Err(format!(
        "Could not download {} from any mirror. {}",
        entry.package_id,
        errors.join("; ")
    ))
}

/// Downloads with up to `jobs` transfers at a time, keeping the given order.
fn download_all(
    access: &RepoAccess,
    mirrors: &[Mirror],
    wanted: &[RepoIndexEntry],
    dir: &Path,
) -> Result<Vec<Download>, String> {
    let next = AtomicUsize::new(0);
    let results: Mutex<BTreeMap<usize, Result<Download, String>>> = Mutex::new(BTreeMap::new());
    let jobs = access.jobs.clamp(1, MAX_JOBS).min(wanted.len().max(1));
    std::thread::scope(|s| {
        for _ in 0..jobs {
            s.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                let Some(entry) = wanted.get(i) else { break };
                let result = download_one(access, mirrors, entry, dir);
                let failed = result.is_err();
                if let Ok(mut map) = results.lock() {
                    map.insert(i, result);
                }
                if failed {
                    // Nothing will be installed, so stop handing out work.
                    next.store(wanted.len(), Ordering::Relaxed);
                }
            });
        }
    });
    let map = results.into_inner().map_err(|e| e.to_string())?;
    let done: Vec<Download> = map.into_values().collect::<Result<_, _>>()?;
    if done.len() != wanted.len() {
        return Err("Not every package was downloaded".into());
    }
    Ok(done)
}

/// Installs in order. If one fails, the ones already done are undone.
fn install_all(
    access: &RepoAccess,
    root: &Path,
    downloads: Vec<Download>,
) -> Result<Vec<InstalledPackage>, String> {
    let mut done: Vec<InstalledPackage> = Vec::new();
    for d in downloads {
        let previous = crate::load_db(root)?
            .get(&d.entry.package_id)
            .map(|r| r.version.clone());
        match install_private(&d.path, root, &access.pubkey) {
            Ok(rec) => done.push(InstalledPackage {
                id: rec.id,
                version: rec.version,
                previous_version: previous,
                sha256: rec.sha256,
                install_dir: rec.install_dir,
                bytes: d.bytes,
                mirror: d.mirror,
            }),
            Err(e) => {
                let mut message = format!("Installing {} failed: {}", d.entry.package_id, e);
                for p in done.iter().rev() {
                    let undone = if p.previous_version.is_some() {
                        crate::rollback_locked(&p.id, root).map(|_| ())
                    } else {
                        crate::remove_locked(&p.id, root)
                    };
                    if let Err(e) = undone {
                        message.push_str(&format!("; could not undo {}: {}", p.id, e));
                    }
                }
                return Err(message);
            }
        }
    }
    Ok(done)
}

fn check_installed_conflicts(
    wanted: &[RepoIndexEntry],
    installed: &BTreeMap<String, InstalledRecord>,
) -> Result<(), String> {
    for e in wanted {
        if let Some(c) = e.conflicts.iter().find(|c| installed.contains_key(*c)) {
            return Err(format!(
                "'{}' conflicts with installed package '{}'",
                e.package_id, c
            ));
        }
    }
    Ok(())
}

pub fn install_remote(access: &RepoAccess, id: &str, root: &Path) -> Result<RemoteReport, String> {
    if !valid_package_id(id) {
        return Err(format!("Invalid package id '{}'", id));
    }
    let key = crate::load_verifying_key(&access.pubkey)?;
    let _lock = lock_root(root)?;
    let mirrors = ranked_mirrors(access, root, &key)?;
    let entries = newest_entries(&mirrors[0].index);
    let target = entries
        .get(id)
        .ok_or_else(|| format!("Package '{}' is not in the repository", id))?
        .clone();
    let order = crate::resolve_install_order(&as_manifests(&entries), &[id.to_string()])?;
    let installed = crate::load_db(root)?;
    let wanted: Vec<RepoIndexEntry> = order
        .iter()
        .filter_map(|p| entries.get(p))
        .filter(|e| {
            installed
                .get(&e.package_id)
                .is_none_or(|r| is_newer(&e.version, &r.version))
        })
        .cloned()
        .collect();
    check_installed_conflicts(&wanted, &installed)?;
    let work = WorkDir::new(root)?;
    let downloads = download_all(access, &mirrors, &wanted, work.path())?;
    let packages = install_all(access, root, downloads)?;
    let record = crate::load_db(root)?
        .remove(id)
        .ok_or("Package is missing after installation")?;
    Ok(RemoteReport {
        ok: true,
        action: "install-remote",
        id: target.package_id,
        already_installed: !packages.iter().any(|p| p.id == id),
        version: record.version,
        install_dir: record.install_dir,
        packages,
    })
}

/// Finds newer versions of installed packages and, unless `check_only`,
/// installs them together with any new dependency.
pub fn update(access: &RepoAccess, root: &Path, check_only: bool) -> Result<UpdateReport, String> {
    let key = crate::load_verifying_key(&access.pubkey)?;
    let _lock = lock_root(root)?;
    let mirrors = ranked_mirrors(access, root, &key)?;
    let entries = newest_entries(&mirrors[0].index);
    let installed = crate::load_db(root)?;
    let updates: Vec<AvailableUpdate> = installed
        .values()
        .filter_map(|r| {
            let e = entries.get(&r.id)?;
            is_newer(&e.version, &r.version).then(|| AvailableUpdate {
                id: r.id.clone(),
                installed: r.version.clone(),
                available: e.version.clone(),
            })
        })
        .collect();
    let mut packages = Vec::new();
    if !check_only && !updates.is_empty() {
        let ids: Vec<String> = updates.iter().map(|u| u.id.clone()).collect();
        let order = crate::resolve_install_order(&as_manifests(&entries), &ids)?;
        let wanted: Vec<RepoIndexEntry> = order
            .iter()
            .filter_map(|p| entries.get(p))
            .filter(|e| {
                installed
                    .get(&e.package_id)
                    .is_none_or(|r| is_newer(&e.version, &r.version))
            })
            .cloned()
            .collect();
        check_installed_conflicts(&wanted, &installed)?;
        let work = WorkDir::new(root)?;
        let downloads = download_all(access, &mirrors, &wanted, work.path())?;
        packages = install_all(access, root, downloads)?;
    }
    Ok(UpdateReport {
        ok: true,
        action: "update",
        applied: !check_only,
        updates,
        packages,
    })
}

pub fn search_remote(
    access: &RepoAccess,
    root: &Path,
    query: &str,
) -> Result<Vec<RepoIndexEntry>, String> {
    let key = crate::load_verifying_key(&access.pubkey)?;
    let mirrors = ranked_mirrors(access, root, &key)?;
    let q = query.to_lowercase();
    Ok(newest_entries(&mirrors[0].index)
        .into_values()
        .filter(|e| e.package_id.to_lowercase().contains(&q) || e.name.to_lowercase().contains(&q))
        .collect())
}

/// Reads a mirror list as used by `select-mirror`, dropping unhealthy ones.
pub fn read_mirror_file(path: &Path) -> Result<Vec<String>, String> {
    let raw = fs::read_to_string(path).map_err(|e| format!("Read mirrors: {}", e))?;
    let mut list: Vec<MirrorEntry> = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
    list.retain(|m| m.healthy);
    list.sort_by_key(|m| (m.priority, m.latency_ms));
    Ok(list.into_iter().map(|m| m.url).collect())
}

fn config_path(root: &Path) -> PathBuf {
    root.join("etc/halalpkg/repos.json")
}

pub fn load_repos(root: &Path) -> Result<Vec<RepoConfig>, String> {
    let path = config_path(root);
    match fs::read(&path) {
        Ok(raw) => {
            serde_json::from_slice(&raw).map_err(|e| format!("Corrupt {}: {}", path.display(), e))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(format!("{}: {}", path.display(), e)),
    }
}

fn save_repos(root: &Path, repos: &[RepoConfig]) -> Result<(), String> {
    let data = serde_json::to_vec_pretty(repos).map_err(|e| e.to_string())?;
    write_atomic(&config_path(root), &data)
}

pub fn add_repo(
    root: &Path,
    name: &str,
    urls: &[String],
    pubkey: &Path,
) -> Result<RepoConfig, String> {
    if !valid_package_id(name) {
        return Err(format!("Invalid repository name '{}'", name));
    }
    for u in urls {
        check_url(u)?;
    }
    let (url, mirrors) = urls.split_first().ok_or("Missing repository URL")?;
    let config = RepoConfig {
        name: name.into(),
        url: url.clone(),
        mirrors: mirrors.to_vec(),
        pubkey_hex: hex_encode(crate::load_verifying_key(pubkey)?.as_bytes()),
    };
    let _lock = lock_root(root)?;
    let mut repos = load_repos(root)?;
    repos.retain(|r| r.name != name);
    repos.push(config.clone());
    save_repos(root, &repos)?;
    Ok(config)
}

pub fn remove_repo(root: &Path, name: &str) -> Result<(), String> {
    let _lock = lock_root(root)?;
    let mut repos = load_repos(root)?;
    let before = repos.len();
    repos.retain(|r| r.name != name);
    if repos.len() == before {
        return Err(format!("Repository '{}' is not configured", name));
    }
    save_repos(root, &repos)
}

/// Packages that several configured repositories offer come from the first one
/// that has the id.
pub fn repo_providing<'a>(
    accesses: &'a [RepoAccess],
    root: &Path,
    id: &str,
) -> Result<&'a RepoAccess, String> {
    let mut errors = Vec::new();
    for a in accesses {
        match search_remote(a, root, id) {
            Ok(found) if found.iter().any(|e| e.package_id == id) => return Ok(a),
            Ok(_) => {}
            Err(e) => errors.push(e),
        }
    }
    let detail = if errors.is_empty() {
        String::new()
    } else {
        format!(" ({})", errors.join("; "))
    };
    Err(format!(
        "Package '{}' is not in any configured repository{}",
        id, detail
    ))
}

/// Removes duplicate URLs while keeping their order.
pub fn unique_urls(urls: Vec<String>) -> Result<Vec<String>, String> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for u in urls {
        check_url(&u)?;
        if seen.insert(u.trim_end_matches('/').to_string()) {
            out.push(u);
        }
    }
    Ok(out)
}

/// Sorts index entries so that the signed index is the same for the same input.
pub fn sort_entries(entries: &mut [RepoIndexEntry]) {
    entries.sort_by(|a, b| {
        a.package_id
            .cmp(&b.package_id)
            .then_with(|| compare(&a.version, &b.version))
            .then_with(|| a.file.cmp(&b.file))
    });
}
