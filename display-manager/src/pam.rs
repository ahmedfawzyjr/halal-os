//! Connects security keys and fingerprints to the system's logins.
//!
//! PAM runs this program through `pam_exec`. That works with every login
//! program: greetd, LightDM, `login` and `sudo`.

use crate::write_private;
use std::fs;
use std::path::{Path, PathBuf};

const MARK: &str = "# added by halaldm";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// After the password. Users without an enrolled key are not asked.
    SecondFactor,
    /// Instead of the password, which stays as the alternative.
    Alternative,
}

fn service_file(root: &Path, service: &str) -> Result<PathBuf, String> {
    let ok = !service.is_empty()
        && service
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "_-".contains(c));
    if !ok {
        return Err(format!("'{}' is not a PAM service", service));
    }
    Ok(root.join("etc/pam.d").join(service))
}

fn without_ours(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut lines = text.lines();
    while let Some(l) = lines.next() {
        if l == MARK {
            lines.next();
        } else {
            out.push(l);
        }
    }
    out
}

/// True for the line that checks the password, directly or by inclusion.
fn checks_password(line: &str) -> bool {
    let words: Vec<&str> = line.split_whitespace().collect();
    match words.as_slice() {
        ["@include", file] => ["common-auth", "login"].contains(file),
        [kind, rest @ ..] => {
            kind.trim_start_matches('-') == "auth"
                && rest
                    .iter()
                    .any(|w| ["pam_unix.so", "common-auth", "login"].contains(w))
        }
        [] => false,
    }
}

fn edit(text: &str, factor: &str, mode: Mode, binary: &str) -> Result<String, String> {
    let mut lines = without_ours(text);
    let at = lines
        .iter()
        .position(|l| checks_password(l))
        .ok_or("This service has no password check to work with")?;
    let (control, at, option) = match mode {
        Mode::Alternative => ("sufficient", at, ""),
        Mode::SecondFactor => ("required", at + 1, " --if-enrolled"),
    };
    let ours = format!(
        "auth {} pam_exec.so quiet stdout {} --pam-check {}{}",
        control, binary, factor, option
    );
    lines.insert(at, &ours);
    lines.insert(at, MARK);
    Ok(lines.join("\n") + "\n")
}

fn write(path: &Path, text: &str) -> Result<(), String> {
    write_private(path, text.as_bytes())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o644)).map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn install(
    root: &Path,
    service: &str,
    factor: &str,
    mode: Mode,
    binary: &str,
) -> Result<PathBuf, String> {
    if !["fido2", "fingerprint"].contains(&factor) {
        return Err(format!("Unknown factor '{}'", factor));
    }
    if factor == "fingerprint" && mode == Mode::SecondFactor {
        return Err("A fingerprint can only be an alternative to the password".into());
    }
    let plain = |c: char| c.is_ascii_alphanumeric() || "/._-+".contains(c);
    if !binary.starts_with('/') || !binary.chars().all(plain) {
        return Err(format!("'{}' is not a usable program path", binary));
    }
    let path = service_file(root, service)?;
    let text = fs::read_to_string(&path).map_err(|e| format!("{}: {}", path.display(), e))?;
    write(&path, &edit(&text, factor, mode, binary)?)?;
    Ok(path)
}

pub fn remove(root: &Path, service: &str) -> Result<PathBuf, String> {
    let path = service_file(root, service)?;
    let text = fs::read_to_string(&path).map_err(|e| format!("{}: {}", path.display(), e))?;
    write(&path, &(without_ours(&text).join("\n") + "\n"))?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIGHTDM: &str = "#%PAM-1.0\nauth requisite pam_nologin.so\n@include common-auth\n\
                           auth optional pam_gnome_keyring.so\n@include common-account\n";

    #[test]
    fn lines_go_to_the_right_place_and_can_be_removed() {
        let bin = "/usr/local/bin/halaldm";
        let second = edit(LIGHTDM, "fido2", Mode::SecondFactor, bin).unwrap();
        let position = |t: &str, s: &str| t.find(s).unwrap();
        assert!(position(&second, "common-auth") < position(&second, "auth required pam_exec"));
        assert!(second.contains("--pam-check fido2 --if-enrolled"));
        let other = edit(&second, "fingerprint", Mode::Alternative, bin).unwrap();
        assert_eq!(other.matches("pam_exec").count(), 1);
        assert!(position(&other, "pam_nologin") < position(&other, "sufficient pam_exec"));
        assert!(position(&other, "sufficient pam_exec") < position(&other, "common-auth"));
        assert_eq!(without_ours(&other).join("\n") + "\n", LIGHTDM);
        assert!(edit("account required x.so\n", "fido2", Mode::Alternative, bin).is_err());
    }
}
