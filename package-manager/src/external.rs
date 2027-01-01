//! Installs packages from other ecosystems: `.deb` through dpkg/apt,
//! `.flatpakref` through flatpak, and `.AppImage` as a desktop application.
//! The caller must supply the expected SHA-256 for every file.

use crate::net::{check_url, Client};
use crate::{lock_root, private_file, sha256_file, state_dir, write_atomic, WorkDir};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const MAX_EXTERNAL_BYTES: u64 = 8 * 1024 * 1024 * 1024;
const APPIMAGE_DIR: &str = "opt/halal-appimages";
const DESKTOP_DIR: &str = "usr/share/applications";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Deb,
    Flatpak,
    AppImage,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExternalRecord {
    pub name: String,
    pub version: String,
    pub format: Format,
    pub sha256: String,
    pub location: String,
    /// Flatpak installation the app went to: `system` or `user`.
    #[serde(default)]
    pub scope: String,
}

pub struct ExternalOptions<'a> {
    pub root: &'a Path,
    pub sha256: &'a str,
    /// Name of an AppImage in menus and for removal.
    pub name: Option<&'a str>,
    /// Install a flatpak for the current user only.
    pub user: bool,
    pub client: &'a Client,
}

fn db_path(root: &Path) -> PathBuf {
    state_dir(root).join("external.json")
}

pub fn load(root: &Path) -> Result<BTreeMap<String, ExternalRecord>, String> {
    let path = db_path(root);
    match fs::read(&path) {
        Ok(raw) => {
            serde_json::from_slice(&raw).map_err(|e| format!("Corrupt {}: {}", path.display(), e))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(BTreeMap::new()),
        Err(e) => Err(format!("{}: {}", path.display(), e)),
    }
}

fn save(root: &Path, db: &BTreeMap<String, ExternalRecord>) -> Result<(), String> {
    let data = serde_json::to_vec_pretty(db).map_err(|e| e.to_string())?;
    write_atomic(&db_path(root), &data)
}

/// Runs a tool without a shell. Its output goes into the error on failure.
fn run(cmd: &mut Command) -> Result<Output, String> {
    let program = cmd.get_program().to_string_lossy().to_string();
    let out = cmd.stdin(Stdio::null()).output().map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            format!("'{}' is not installed", program)
        } else {
            format!("{}: {}", program, e)
        }
    })?;
    if out.status.success() {
        return Ok(out);
    }
    let mut text = String::from_utf8_lossy(&out.stderr).trim().to_string();
    if text.is_empty() {
        text = String::from_utf8_lossy(&out.stdout).trim().to_string();
    }
    Err(format!("{} failed ({}): {}", program, out.status, text))
}

fn has_tool(name: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|p| {
        std::env::split_paths(&p).any(|d| d.is_absolute() && d.join(name).is_file())
    })
}

fn detect(path: &Path) -> Result<Format, String> {
    let mut head = Vec::new();
    File::open(path)
        .map_err(|e| e.to_string())?
        .take(64 * 1024)
        .read_to_end(&mut head)
        .map_err(|e| e.to_string())?;
    if head.len() >= 11 && head.starts_with(b"\x7fELF") && head[8..10] == *b"AI" {
        return match head[10] {
            1 | 2 => Ok(Format::AppImage),
            n => Err(format!("Unknown AppImage type {}", n)),
        };
    }
    if head.starts_with(b"!<arch>\ndebian-binary") {
        return Ok(Format::Deb);
    }
    if String::from_utf8_lossy(&head)
        .lines()
        .any(|l| l.trim() == "[Flatpak Ref]")
    {
        return Ok(Format::Flatpak);
    }
    Err("Not a .deb, .flatpakref or .AppImage file".into())
}

/// Brings the file into a private directory and checks it there, so nobody
/// can swap it between the check and the installation.
fn fetch_verified(source: &str, work: &WorkDir, opts: &ExternalOptions) -> Result<PathBuf, String> {
    let expected = opts.sha256.trim().to_ascii_lowercase();
    if expected.len() != 64 || !expected.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("--sha256 must be 64 hex digits".into());
    }
    let dest = work.path().join("download");
    let actual = if source.contains("://") {
        opts.client.fetch_file(source, &dest, MAX_EXTERNAL_BYTES)?.1
    } else {
        let mut from = File::open(source).map_err(|e| format!("{}: {}", source, e))?;
        std::io::copy(&mut from, &mut private_file(&dest)?).map_err(|e| e.to_string())?;
        sha256_file(&dest)?
    };
    if actual != expected {
        return Err(format!(
            "SHA-256 mismatch: expected {}, got {}",
            expected, actual
        ));
    }
    Ok(dest)
}

fn is_system_root(root: &Path) -> bool {
    root.canonicalize().is_ok_and(|p| p == Path::new("/"))
}

fn absolute_root(root: &Path) -> Result<PathBuf, String> {
    fs::create_dir_all(root).map_err(|e| e.to_string())?;
    root.canonicalize().map_err(|e| e.to_string())
}

fn valid_deb_name(name: &str) -> bool {
    name.len() >= 2
        && name.starts_with(|c: char| c.is_ascii_alphanumeric())
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "+-.".contains(c))
}

fn install_deb(file: &Path, sha: &str, root: &Path) -> Result<ExternalRecord, String> {
    let deb = file.with_file_name("package.deb");
    fs::rename(file, &deb).map_err(|e| e.to_string())?;
    let field = |name: &str| -> Result<String, String> {
        let out = run(Command::new("dpkg-deb").arg("--field").arg(&deb).arg(name))?;
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
    };
    let name = field("Package")?;
    if !valid_deb_name(&name) {
        return Err(format!("Invalid Debian package name '{}'", name));
    }
    let system = is_system_root(root);
    let root = absolute_root(root)?;
    let mut query = Command::new("dpkg-query");
    if system {
        if has_tool("apt-get") {
            // apt also installs the dependencies, from its signed sources.
            run(Command::new("apt-get")
                .env("DEBIAN_FRONTEND", "noninteractive")
                .args([
                    "install",
                    "-y",
                    "--no-install-recommends",
                    "--allow-downgrades",
                ])
                .arg(&deb))?;
        } else {
            run(Command::new("dpkg")
                .env("DEBIAN_FRONTEND", "noninteractive")
                .arg("--install")
                .arg(&deb))?;
        }
    } else {
        let admin = root.join("var/lib/dpkg");
        for d in ["info", "updates", "triggers"] {
            fs::create_dir_all(admin.join(d)).map_err(|e| e.to_string())?;
        }
        for f in ["status", "available"] {
            fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(admin.join(f))
                .map_err(|e| e.to_string())?;
        }
        run(Command::new("dpkg")
            .env("DEBIAN_FRONTEND", "noninteractive")
            .arg(format!("--root={}", root.display()))
            .arg("--install")
            .arg(&deb))?;
        query.arg(format!("--admindir={}", admin.display()));
    }
    // Trust dpkg's own database, not the exit code alone.
    let out = run(query
        .args(["--show", "--showformat=${db:Status-Status} ${Version}"])
        .arg(&name))?;
    let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let version = text
        .strip_prefix("installed ")
        .ok_or_else(|| format!("dpkg reports '{}' for {}", text, name))?;
    Ok(ExternalRecord {
        name,
        version: version.to_string(),
        format: Format::Deb,
        sha256: sha.into(),
        location: root.to_string_lossy().to_string(),
        scope: String::new(),
    })
}

/// Values of the `[Flatpak Ref]` group.
fn parse_flatpakref(text: &str) -> BTreeMap<String, String> {
    let mut inside = false;
    let mut out = BTreeMap::new();
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            inside = line == "[Flatpak Ref]";
        } else if let (true, Some((k, v))) = (inside, line.split_once('=')) {
            out.insert(k.trim().to_string(), v.trim().to_string());
        }
    }
    out
}

fn valid_flatpak_id(id: &str) -> bool {
    id.len() <= 255
        && id.split('.').count() >= 2
        && id.split('.').all(|p| {
            !p.is_empty()
                && !p.starts_with(|c: char| c.is_ascii_digit() || c == '-')
                && p.chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        })
}

/// Flatpak command for the chosen installation, below another root if needed.
fn flatpak_command(root: &Path, subcommand: &str, scope: &str) -> Result<Command, String> {
    let mut cmd = Command::new("flatpak");
    if !is_system_root(root) {
        let base = absolute_root(root)?;
        cmd.env("FLATPAK_SYSTEM_DIR", base.join("var/lib/flatpak"));
        cmd.env("FLATPAK_USER_DIR", base.join("var/lib/flatpak-user"));
    }
    cmd.env("LC_ALL", "C.UTF-8")
        .arg(subcommand)
        .arg(format!("--{}", scope));
    Ok(cmd)
}

fn install_flatpak(
    file: &Path,
    sha: &str,
    opts: &ExternalOptions,
) -> Result<ExternalRecord, String> {
    let text = fs::read_to_string(file).map_err(|e| e.to_string())?;
    let keys = parse_flatpakref(&text);
    let get = |k: &str| keys.get(k).cloned().unwrap_or_default();
    let (id, url) = (get("Name"), get("Url"));
    if !valid_flatpak_id(&id) {
        return Err(format!("Invalid flatpak application id '{}'", id));
    }
    check_url(&url)?;
    if get("GPGKey").is_empty() {
        return Err("The flatpakref has no GPGKey, so its content cannot be verified".into());
    }
    let reference = file.with_file_name("app.flatpakref");
    fs::rename(file, &reference).map_err(|e| e.to_string())?;
    let scope = if opts.user { "user" } else { "system" };
    run(flatpak_command(opts.root, "install", scope)?
        .args(["--noninteractive", "--assumeyes", "--from"])
        .arg(&reference))?;
    let info = run(flatpak_command(opts.root, "info", scope)?.arg(&id))?;
    let version = String::from_utf8_lossy(&info.stdout)
        .lines()
        .find_map(|l| {
            l.trim()
                .strip_prefix("Version:")
                .map(|v| v.trim().to_string())
        })
        .unwrap_or_else(|| "unknown".into());
    Ok(ExternalRecord {
        location: format!("flatpak:{}", id),
        name: id,
        version,
        format: Format::Flatpak,
        sha256: sha.into(),
        scope: scope.into(),
    })
}

fn valid_app_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name.starts_with(|c: char| c.is_ascii_alphanumeric())
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
}

fn appimage_paths(root: &Path, name: &str) -> (PathBuf, PathBuf) {
    (
        root.join(APPIMAGE_DIR).join(format!("{}.AppImage", name)),
        root.join(DESKTOP_DIR)
            .join(format!("halal-appimage-{}.desktop", name)),
    )
}

/// ELF machine number this build can run, if known.
fn native_machine() -> Option<u16> {
    match std::env::consts::ARCH {
        "x86_64" => Some(62),
        "aarch64" => Some(183),
        _ => None,
    }
}

fn install_appimage(
    source: &str,
    file: &Path,
    sha: &str,
    opts: &ExternalOptions,
) -> Result<ExternalRecord, String> {
    let mut header = [0u8; 20];
    File::open(file)
        .and_then(|mut f| f.read_exact(&mut header))
        .map_err(|_| "The AppImage is truncated".to_string())?;
    let machine = u16::from_le_bytes([header[18], header[19]]);
    if native_machine().is_some_and(|m| m != machine) {
        return Err("The AppImage is for another processor type".into());
    }
    let stem = source
        .rsplit('/')
        .next()
        .and_then(|f| f.rsplit_once('.'))
        .map(|(s, _)| s.to_string())
        .unwrap_or_default();
    let name = opts.name.map(str::to_string).unwrap_or(stem);
    if !valid_app_name(&name) {
        return Err(format!(
            "'{}' is not a usable application name; pass --name with letters, digits, '.', '_' or '-'",
            name
        ));
    }
    let (binary, desktop) = appimage_paths(opts.root, &name);
    let dir = binary.parent().ok_or("No install directory")?;
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let staged = dir.join(format!(".{}-{}", name, crate::random_hex()?));
    let placed = (|| {
        let mut out = private_file(&staged)?;
        let mut from = File::open(file).map_err(|e| e.to_string())?;
        std::io::copy(&mut from, &mut out).map_err(|e| e.to_string())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            out.set_permissions(fs::Permissions::from_mode(0o755))
                .map_err(|e| e.to_string())?;
        }
        out.sync_all().map_err(|e| e.to_string())?;
        fs::rename(&staged, &binary).map_err(|e| e.to_string())
    })();
    if let Err(e) = placed {
        let _ = fs::remove_file(&staged);
        return Err(e);
    }
    let entry = format!(
        "[Desktop Entry]\nType=Application\nName={}\nExec=/{}/{}.AppImage %U\nTerminal=false\nCategories=Utility;\n",
        name, APPIMAGE_DIR, name
    );
    write_atomic(&desktop, entry.as_bytes())?;
    Ok(ExternalRecord {
        name,
        version: "unknown".into(),
        format: Format::AppImage,
        sha256: sha.into(),
        location: binary.to_string_lossy().to_string(),
        scope: String::new(),
    })
}

/// Installs a local file or an `https://` download.
pub fn install(source: &str, opts: &ExternalOptions) -> Result<ExternalRecord, String> {
    let _lock = lock_root(opts.root)?;
    let work = WorkDir::new(opts.root)?;
    let file = fetch_verified(source, &work, opts)?;
    let sha = opts.sha256.trim().to_ascii_lowercase();
    let record = match detect(&file)? {
        Format::Deb => install_deb(&file, &sha, opts.root)?,
        Format::Flatpak => install_flatpak(&file, &sha, opts)?,
        Format::AppImage => install_appimage(source, &file, &sha, opts)?,
    };
    let mut db = load(opts.root)?;
    db.insert(record.name.clone(), record.clone());
    save(opts.root, &db)?;
    Ok(record)
}

pub fn remove(name: &str, root: &Path) -> Result<(), String> {
    let _lock = lock_root(root)?;
    let mut db = load(root)?;
    let record = db
        .get(name)
        .cloned()
        .ok_or_else(|| format!("'{}' was not installed by halalpkg", name))?;
    match record.format {
        Format::Deb => {
            if !valid_deb_name(name) {
                return Err("Invalid package name".into());
            }
            let mut cmd = Command::new("dpkg");
            if !is_system_root(root) {
                cmd.arg(format!("--root={}", absolute_root(root)?.display()));
            }
            run(cmd
                .env("DEBIAN_FRONTEND", "noninteractive")
                .arg("--remove")
                .arg(name))?;
        }
        Format::Flatpak => {
            if !valid_flatpak_id(name) || !matches!(record.scope.as_str(), "user" | "system") {
                return Err("Invalid flatpak record".into());
            }
            run(flatpak_command(root, "uninstall", &record.scope)?
                .args(["--noninteractive", "--assumeyes"])
                .arg(name))?;
        }
        Format::AppImage => {
            if !valid_app_name(name) {
                return Err("Invalid application name".into());
            }
            let (binary, desktop) = appimage_paths(root, name);
            for p in [binary, desktop] {
                match fs::remove_file(&p) {
                    Ok(()) => {}
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                    Err(e) => return Err(format!("{}: {}", p.display(), e)),
                }
            }
        }
    }
    db.remove(name);
    save(root, &db)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_that_reach_commands_or_paths_are_checked() {
        assert!(valid_app_name("Quran-Player_1.2"));
        for bad in ["", "../evil", "a b", "x\nExec=sh", "-rf", ".hidden"] {
            assert!(!valid_app_name(bad), "{:?}", bad);
        }
        assert!(valid_flatpak_id("org.halalos.Quran"));
        assert!(!valid_flatpak_id("--system"));
        assert!(!valid_flatpak_id("org..x"));
        assert!(valid_deb_name("halal-quran"));
        assert!(!valid_deb_name("--force-all"));
    }

    #[test]
    fn flatpakref_keys_come_only_from_its_own_group() {
        let keys = parse_flatpakref(
            "[Other]\nUrl=http://evil\n[Flatpak Ref]\nName=org.a.B\nUrl=https://r.example\n",
        );
        assert_eq!(keys["Url"], "https://r.example");
        assert_eq!(keys["Name"], "org.a.B");
    }
}
