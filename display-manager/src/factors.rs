//! Hardware factors for a login: FIDO2 security keys, such as YubiKeys, and
//! fingerprint readers. Everything that goes wrong means "no".

use crate::tools::Tools;
use crate::{random_bytes, write_private};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

/// Keys answer only for the name they were registered with.
const RELYING_PARTY: &str = "login.halal-os";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SecurityKey {
    /// What the user calls it, or the product's name.
    pub label: String,
    pub credential_id: String,
    pub public_key_pem: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct KeyStore {
    pub users: BTreeMap<String, Vec<SecurityKey>>,
}

impl KeyStore {
    /// A missing file means that nobody has a key. A damaged one, or one that
    /// others could have changed, is an error.
    pub fn load(path: &Path) -> Result<Self, String> {
        let raw = match fs::read(path) {
            Ok(r) => r,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(format!("{}: {}", path.display(), e)),
        };
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            let m = fs::metadata(path).map_err(|e| e.to_string())?;
            let me = unsafe { libc::geteuid() };
            if m.mode() & 0o022 != 0 || (m.uid() != me && m.uid() != 0) {
                return Err(format!("{} can be changed by others", path.display()));
            }
        }
        serde_json::from_slice(&raw).map_err(|e| format!("{}: {}", path.display(), e))
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        let data = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        write_private(path, &data)
    }
}

/// Users end up in files with one value per line and as tool arguments.
pub fn check_username(user: &str) -> Result<(), String> {
    let ok = !user.is_empty()
        && user.len() <= 64
        && !user.starts_with(['-', '.'])
        && user
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._-@".contains(c));
    if ok {
        Ok(())
    } else {
        Err(format!("'{}' is not a valid user name", user))
    }
}

fn base64(data: &[u8]) -> String {
    const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for c in data.chunks(3) {
        let n = c.iter().fold(0u32, |n, b| n << 8 | u32::from(*b)) << (8 * (3 - c.len()));
        for i in 0..4 {
            if i <= c.len() {
                out.push(DIGITS[(n >> (18 - 6 * i)) as usize & 63] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

fn is_base64(text: &str) -> bool {
    !text.is_empty()
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"+/=".contains(&b))
}

/// A fresh value that the key signs, so that old answers are worth nothing.
fn challenge() -> String {
    base64(&Sha256::digest(random_bytes::<32>()))
}

/// Connected keys as (device, description).
pub fn connected_keys(tools: &Tools) -> Result<Vec<(String, String)>, String> {
    Ok(tools
        .run("fido2-token", &["-L"], "")?
        .lines()
        .filter_map(|l| {
            let (device, about) = l.split_once(": ")?;
            let name = about
                .rsplit_once('(')
                .map_or(about, |(_, n)| n.trim_end_matches(')'));
            (device.starts_with('/')).then(|| (device.to_string(), name.to_string()))
        })
        .collect())
}

pub fn enroll_key(
    tools: &Tools,
    store: &mut KeyStore,
    user: &str,
    label: Option<&str>,
) -> Result<SecurityKey, String> {
    check_username(user)?;
    let keys = connected_keys(tools)?;
    let [(device, name)] = keys.as_slice() else {
        return Err(match keys.len() {
            0 => "No security key is connected".into(),
            n => format!("{} keys are connected. Leave only the new one.", n),
        });
    };
    eprintln!("Touch your security key ({}).", name);
    let challenge = challenge();
    let input = format!(
        "{}\n{}\n{}\n{}\n",
        challenge,
        RELYING_PARTY,
        user,
        base64(&random_bytes::<32>())
    );
    let made = tools.run("fido2-cred", &["-M", device, "es256"], &input)?;
    let mut lines = made.lines();
    if (lines.next(), lines.next()) != (Some(challenge.as_str()), Some(RELYING_PARTY)) {
        return Err("The key answered another question".into());
    }
    let verified = tools.run("fido2-cred", &["-V", "es256"], &made)?;
    let (id, pem) = verified
        .split_once('\n')
        .ok_or("fido2-cred gave no credential")?;
    if !is_base64(id) || !pem.starts_with("-----BEGIN PUBLIC KEY-----") {
        return Err("fido2-cred gave no credential".into());
    }
    let key = SecurityKey {
        label: label.unwrap_or(name).to_string(),
        credential_id: id.to_string(),
        public_key_pem: pem.to_string(),
    };
    store
        .users
        .entry(user.to_string())
        .or_default()
        .push(key.clone());
    Ok(key)
}

/// A file that only we can read and that is gone afterwards.
struct TempFile(std::path::PathBuf);

impl TempFile {
    fn new(data: &str) -> Result<Self, String> {
        let name: String = random_bytes::<16>()
            .iter()
            .map(|b| format!("{:02x}", b))
            .collect();
        let path = std::env::temp_dir().join(format!("halaldm-{}", name));
        write_private(&path, data.as_bytes())?;
        Ok(Self(path))
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

/// Asks the connected keys to sign a new challenge. The signature, the
/// relying party and the touch are checked by libfido2 against values from
/// here, not against what the key claims to have signed.
pub fn verify_key(tools: &Tools, store: &KeyStore, user: &str) -> Result<String, String> {
    check_username(user)?;
    let enrolled = store
        .users
        .get(user)
        .filter(|k| !k.is_empty())
        .ok_or("No security key is enrolled")?;
    let connected = connected_keys(tools)?;
    if connected.is_empty() {
        return Err("No security key is connected".into());
    }
    let mut problem = String::new();
    for (device, _) in &connected {
        for key in enrolled {
            match assert_with(tools, device, key) {
                Ok(()) => return Ok(key.label.clone()),
                Err(e) => problem = e,
            }
        }
    }
    Err(problem)
}

fn assert_with(tools: &Tools, device: &str, key: &SecurityKey) -> Result<(), String> {
    let challenge = challenge();
    let question = format!("{}\n{}\n{}\n", challenge, RELYING_PARTY, key.credential_id);
    let answer = tools.run("fido2-assert", &["-G", "-p", device], &question)?;
    let answer: Vec<&str> = answer.lines().collect();
    let (Some(data), Some(signature)) = (answer.get(2), answer.get(3)) else {
        return Err("The key gave an incomplete answer".into());
    };
    let public = TempFile::new(&key.public_key_pem)?;
    let claim = format!(
        "{}\n{}\n{}\n{}\n",
        challenge, RELYING_PARTY, data, signature
    );
    let path = public.0.to_str().ok_or("Invalid temporary path")?;
    tools
        .run("fido2-assert", &["-V", "-p", path, "es256"], &claim)
        .map(|_| ())
}

/// Compares a finger with the ones enrolled through fprintd.
pub fn verify_fingerprint(tools: &Tools, user: &str) -> Result<(), String> {
    check_username(user)?;
    eprintln!("Put your finger on the reader.");
    let out = tools.run("fprintd-verify", &[user], "")?;
    // Older versions exit with 0 after any completed comparison.
    let matched = out
        .lines()
        .filter_map(|l| l.trim().strip_prefix("Verify result: "))
        .next_back()
        .is_some_and(|r| r.split(' ').next() == Some("verify-match"));
    if matched {
        Ok(())
    } else {
        Err("The fingerprint does not match".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_matches_the_standard() {
        for (data, text) in [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foobar", "Zm9vYmFy"),
        ] {
            assert_eq!(base64(data.as_bytes()), text);
        }
    }

    #[test]
    fn user_names_cannot_add_lines_or_options() {
        for bad in ["", "-f", "a\nb", "../x", "a b"] {
            assert!(check_username(bad).is_err());
        }
        assert!(check_username("maryam.ali").is_ok());
    }
}
