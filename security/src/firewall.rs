//! Network rules for single applications and for countries, enforced by
//! nftables. An app is recognised by the cgroup the launcher puts it in, or by
//! the user id it runs as.

use halal_runtime::{app_cgroup_path, cgroup_depth};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::io::Write as _;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const CGROUP_ROOT: &str = "/sys/fs/cgroup";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Mode {
    /// No network at all.
    Deny,
    /// Only the listed destinations, and name lookup.
    AllowListed,
    /// Everything except the listed destinations.
    BlockListed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Destination {
    /// Address or network, for example `192.168.0.0/16`.
    pub network: String,
    /// TCP and UDP port, or all ports.
    #[serde(default)]
    pub port: Option<u16>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppPolicy {
    pub mode: Mode,
    #[serde(default)]
    pub destinations: Vec<Destination>,
    /// Match this user id instead of the app's cgroup.
    #[serde(default)]
    pub uid: Option<u32>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Policies {
    pub apps: BTreeMap<String, AppPolicy>,
}

fn valid_app_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && !id.starts_with('.')
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
}

impl Destination {
    /// Reads `NETWORK`, `NETWORK:PORT` or `[IPv6]:PORT`.
    pub fn parse(text: &str) -> Result<Self, String> {
        let bad = || format!("'{}' is not an address, network or address:port", text);
        let (network, port) = match text.strip_prefix('[') {
            Some(rest) => {
                let (net, port) = rest.split_once("]:").ok_or_else(bad)?;
                (net, Some(port))
            }
            None if text.matches(':').count() == 1 => {
                let (net, port) = text.split_once(':').ok_or_else(bad)?;
                (net, Some(port))
            }
            None => (text, None),
        };
        let d = Self {
            network: network.to_string(),
            port: port.map(|p| p.parse().map_err(|_| bad())).transpose()?,
        };
        d.checked_network()?;
        Ok(d)
    }

    /// The network in canonical form. The file that holds it could have been
    /// edited, and the text goes into a firewall script.
    fn checked_network(&self) -> Result<(bool, String), String> {
        let bad = || format!("Invalid network '{}'", self.network);
        let (ip, bits) = match self.network.split_once('/') {
            Some((ip, bits)) => (ip, Some(bits.parse::<u8>().map_err(|_| bad())?)),
            None => (self.network.as_str(), None),
        };
        let ip: IpAddr = ip.parse().map_err(|_| bad())?;
        let max = if ip.is_ipv4() { 32 } else { 128 };
        let bits = bits.unwrap_or(max);
        if bits > max {
            return Err(bad());
        }
        Ok((ip.is_ipv4(), format!("{}/{}", ip, bits)))
    }

    fn matcher(&self) -> Result<String, String> {
        let (v4, network) = self.checked_network()?;
        let family = if v4 { "ip" } else { "ip6" };
        let port = self.port.map_or(String::new(), |p| {
            format!(" meta l4proto {{ tcp, udp }} th dport {}", p)
        });
        Ok(format!("{} daddr {}{}", family, network, port))
    }
}

impl Policies {
    pub fn load(path: &Path) -> Result<Self, String> {
        match fs::read(path) {
            Ok(raw) => serde_json::from_slice(&raw)
                .map_err(|e| format!("Corrupt {}: {}", path.display(), e)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(format!("{}: {}", path.display(), e)),
        }
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        let data = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        crate::write_private(path, &data)
    }

    pub fn set(&mut self, app: &str, policy: AppPolicy) -> Result<(), String> {
        if !valid_app_id(app) {
            return Err(format!("Invalid app id '{}'", app));
        }
        for d in &policy.destinations {
            d.checked_network()?;
        }
        self.apps.insert(app.to_string(), policy);
        Ok(())
    }

    /// Builds the complete script. Loading it replaces our earlier rules in
    /// one step, so there is no moment without rules.
    pub fn ruleset(
        &self,
        cgroup: impl Fn(&str) -> Option<(String, usize)>,
    ) -> Result<String, String> {
        let (mut jumps, mut chains) = (String::new(), String::new());
        for (i, (app, policy)) in self.apps.iter().enumerate() {
            if !valid_app_id(app) {
                return Err(format!("Invalid app id '{}'", app));
            }
            let who = match policy.uid {
                Some(0) => return Err("Rules for root would affect the whole system".into()),
                Some(uid) => format!("meta skuid {}", uid),
                None => {
                    let (path, depth) =
                        cgroup(app).ok_or_else(|| format!("There is no cgroup for '{}'", app))?;
                    format!("socket cgroupv2 level {} \"{}\"", depth, path)
                }
            };
            let _ = writeln!(jumps, "    {} counter jump app_{}", who, i);
            let _ = writeln!(chains, "  chain app_{} {{\n    # {}", i, app);
            match policy.mode {
                Mode::Deny => chains.push_str("    counter reject\n"),
                Mode::AllowListed => {
                    chains.push_str("    meta l4proto { tcp, udp } th dport 53 accept\n");
                    for d in &policy.destinations {
                        let _ = writeln!(chains, "    {} accept", d.matcher()?);
                    }
                    chains.push_str("    counter reject\n");
                }
                Mode::BlockListed => {
                    for d in &policy.destinations {
                        let _ = writeln!(chains, "    {} counter reject", d.matcher()?);
                    }
                }
            }
            chains.push_str("  }\n");
        }
        Ok(format!(
            "table inet halal_apps\ndelete table inet halal_apps\n\
             table inet halal_apps {{\n{}  chain output {{\n    \
             type filter hook output priority -10; policy accept;\n{}  }}\n}}\n",
            chains, jumps
        ))
    }
}

/// Path that nftables uses for an app's cgroup, and its depth in the tree.
pub fn cgroup_of(app: &str) -> Option<(String, usize)> {
    let path = app_cgroup_path(app)?;
    let depth = cgroup_depth(&path)?;
    let relative = path.strip_prefix(CGROUP_ROOT).ok()?;
    Some((relative.to_str()?.to_string(), depth))
}

/// Feeds a script to `nft`, which applies all of it or nothing.
pub fn run_nft(rules: &str) -> Result<(), String> {
    let mut child = Command::new("nft")
        .args(["-f", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Cannot run nft: {}", e))?;
    if let Some(mut stdin) = child.stdin.take() {
        // If nft stops reading, its error message below says why.
        let _ = stdin.write_all(rules.as_bytes());
    }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    if out.status.success() {
        return Ok(());
    }
    Err(format!(
        "nft refused the rules: {}",
        String::from_utf8_lossy(&out.stderr).trim()
    ))
}

/// Creates the cgroups, because nftables needs them to exist, and loads the
/// rules.
pub fn apply(policies: &Policies) -> Result<(), String> {
    for (app, _) in policies.apps.iter().filter(|(_, p)| p.uid.is_none()) {
        let path = app_cgroup_path(app).ok_or("No writable cgroup v2 tree (needs root)")?;
        fs::create_dir_all(&path).map_err(|e| format!("{}: {}", path.display(), e))?;
    }
    run_nft(&policies.ruleset(cgroup_of)?)
}

fn v4_range(a: &str, b: &str) -> Option<(IpAddr, IpAddr)> {
    let parse = |s: &str| {
        s.parse::<u32>()
            .map(Ipv4Addr::from)
            .or_else(|_| s.parse())
            .ok()
    };
    Some((IpAddr::V4(parse(a)?), IpAddr::V4(parse(b)?)))
}

/// Address ranges of the countries, from `first,last,CC` lines. This is the
/// format of Debian's tor-geoipdb and of the DB-IP country list.
fn country_ranges(text: &str, countries: &[String]) -> Vec<(IpAddr, IpAddr)> {
    text.lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|line| {
            let mut f = line.split(',').map(|v| v.trim().trim_matches('"'));
            let (a, b, cc) = (f.next()?, f.next()?, f.next()?);
            if !countries.iter().any(|c| c == cc) {
                return None;
            }
            v4_range(a, b).or_else(|| {
                let v6 = |s: &str| s.parse::<Ipv6Addr>().ok().map(IpAddr::V6);
                Some((v6(a)?, v6(b)?))
            })
        })
        .filter(|(a, b)| a <= b)
        .collect()
}

pub fn geo_ruleset(files: &[PathBuf], countries: &[String]) -> Result<String, String> {
    let countries: Vec<String> = countries
        .iter()
        .map(|c| c.trim().to_ascii_uppercase())
        .collect();
    if let Some(bad) = countries
        .iter()
        .find(|c| c.len() != 2 || !c.bytes().all(|b| b.is_ascii_uppercase()))
    {
        return Err(format!("'{}' is not a two-letter country code", bad));
    }
    let mut ranges = Vec::new();
    for f in files {
        let text = fs::read_to_string(f).map_err(|e| format!("{}: {}", f.display(), e))?;
        ranges.extend(country_ranges(&text, &countries));
    }
    if ranges.is_empty() {
        return Err(format!(
            "No address ranges for {} in the country database",
            countries.join(", ")
        ));
    }
    let set = |v4: bool| {
        let list: Vec<String> = ranges
            .iter()
            .filter(|(a, _)| a.is_ipv4() == v4)
            .map(|(a, b)| {
                if a == b {
                    a.to_string()
                } else {
                    format!("{}-{}", a, b)
                }
            })
            .collect();
        let (name, kind) = if v4 {
            ("blocked4", "ipv4_addr")
        } else {
            ("blocked6", "ipv6_addr")
        };
        let elements = if list.is_empty() {
            String::new()
        } else {
            format!("    elements = {{ {} }}\n", list.join(", "))
        };
        format!(
            "  set {} {{\n    type {}\n    flags interval\n    auto-merge\n{}  }}\n",
            name, kind, elements
        )
    };
    Ok(format!(
        "table inet halal_geoblock\ndelete table inet halal_geoblock\n\
         table inet halal_geoblock {{\n{}{}  chain output {{\n    \
         type filter hook output priority 10; policy accept;\n    \
         ip daddr @blocked4 counter reject comment \"geoblock:{}\"\n    \
         ip6 daddr @blocked6 counter reject\n  }}\n  chain input {{\n    \
         type filter hook input priority 10; policy accept;\n    \
         ct state established,related accept\n    \
         ip saddr @blocked4 counter drop\n    ip6 saddr @blocked6 counter drop\n  }}\n}}\n",
        set(true),
        set(false),
        countries.join("+")
    ))
}

pub fn geo_unblock() -> Result<(), String> {
    run_nft("table inet halal_geoblock\ndelete table inet halal_geoblock\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn destinations_are_checked() {
        let d = Destination::parse("10.0.0.0/8:443").unwrap();
        assert_eq!((d.network.as_str(), d.port), ("10.0.0.0/8", Some(443)));
        assert_eq!(
            Destination::parse("[2001:db8::1]:80").unwrap().port,
            Some(80)
        );
        assert_eq!(Destination::parse("2001:db8::/32").unwrap().port, None);
        for bad in [
            "",
            "example.com",
            "10.0.0.0/33",
            "1.2.3.4; flush ruleset",
            "1.2.3.4:x",
        ] {
            assert!(Destination::parse(bad).is_err(), "{}", bad);
        }
    }

    #[test]
    fn country_database_formats_are_read() {
        let text = "# comment\n16777216,16777471,AU\n1.0.1.0,1.0.3.255,CN\n\
                    2001:200::,2001:200:ffff:ffff:ffff:ffff:ffff:ffff,JP\n";
        let r = |c: &str| country_ranges(text, &[c.to_string()]);
        assert_eq!(r("AU")[0].0.to_string(), "1.0.0.0");
        assert_eq!(r("CN")[0].1.to_string(), "1.0.3.255");
        assert_eq!(r("JP").len(), 1);
        assert!(r("EG").is_empty());
    }
}
