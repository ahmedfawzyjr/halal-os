//! Halal Runtime (Layer 2 — v2.0)
//! Capability-based application runtime featuring:
//!   - Manifest & security policy validator (deterministic SHA-256 policy digest)
//!   - OCI Linux seccomp-BPF JSON generator (default-deny, optional network syscalls)
//!   - Linux namespace + cgroup v2 resource spec generator
//!   - Capability-scoped in-memory IPC broker (`ipc:publish:<topic>` / `ipc:subscribe:<topic>`)
//!   - Isolated process runner: user, mount, PID, IPC, UTS and network
//!     namespaces, a seccomp filter, no capabilities and resource limits
//!   - Device and desktop access only for the capabilities that were granted

#[cfg(target_os = "linux")]
mod cgroup;
#[cfg(target_os = "linux")]
pub mod grants;
#[cfg(target_os = "linux")]
pub mod sandbox;
#[cfg(target_os = "linux")]
mod seccomp;
#[cfg(target_os = "linux")]
mod x11;

#[cfg(target_os = "linux")]
pub use cgroup::{app_cgroup_path, cgroup_depth};

use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    h.finalize().iter().map(|b| format!("{:02x}", b)).collect()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResourceLimits {
    pub max_memory_mb: u64,
    pub max_cpu_pct: u8,
    pub max_open_files: u32,
    #[serde(default = "default_network_mode")]
    pub network_mode: String,
}

fn default_network_mode() -> String {
    "none".into()
}

impl Default for ResourceLimits {
    fn default() -> Self {
        Self {
            max_memory_mb: 512,
            max_cpu_pct: 50,
            max_open_files: 256,
            network_mode: "none".into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppRuntimeManifest {
    pub app_id: String,
    pub version: String,
    pub entrypoint: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub capabilities: Vec<String>,
    #[serde(default)]
    pub env_allowlist: Vec<String>,
    #[serde(default)]
    pub resource_limits: ResourceLimits,
    #[serde(default)]
    pub read_only_paths: Vec<String>,
    #[serde(default)]
    pub writable_paths: Vec<String>,
    #[serde(default)]
    pub run_as_root: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuntimePolicy {
    pub denied_capabilities: Vec<String>,
    pub blocked_env_prefixes: Vec<String>,
    pub max_memory_cap_mb: u64,
    pub require_non_root: bool,
}

impl Default for RuntimePolicy {
    fn default() -> Self {
        Self {
            denied_capabilities: vec![
                "CAP_SYS_ADMIN".into(),
                "CAP_SYS_PTRACE".into(),
                "raw_socket".into(),
                "kernel_module".into(),
            ],
            blocked_env_prefixes: vec![
                "TELEMETRY_".into(),
                "TRACKING_".into(),
                "ANALYTICS_".into(),
            ],
            max_memory_cap_mb: 4096,
            require_non_root: true,
        }
    }
}

/// Validate an app manifest against RuntimePolicy. Returns deterministic SHA-256 policy digest.
pub fn validate_manifest(
    manifest: &AppRuntimeManifest,
    policy: &RuntimePolicy,
) -> Result<String, Vec<String>> {
    let mut violations = Vec::new();

    if manifest.app_id.trim().is_empty()
        || !manifest
            .app_id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
    {
        violations.push("Invalid app_id (allowed: ASCII alphanumeric, '.', '-', '_')".into());
    }
    if manifest.version.trim().is_empty() {
        violations.push("version must not be empty".into());
    }
    if manifest.entrypoint.trim().is_empty() {
        violations.push("entrypoint must not be empty".into());
    }
    if policy.require_non_root && manifest.run_as_root {
        violations.push("Policy requires non-root execution (run_as_root must be false)".into());
    }

    let denied: BTreeSet<String> = policy
        .denied_capabilities
        .iter()
        .map(|s| s.to_ascii_lowercase())
        .collect();
    for cap in &manifest.capabilities {
        if denied.contains(&cap.to_ascii_lowercase()) {
            violations.push(format!("Denied capability requested: {}", cap));
        }
    }

    for env_key in &manifest.env_allowlist {
        let up = env_key.to_ascii_uppercase();
        for pfx in &policy.blocked_env_prefixes {
            if up.starts_with(&pfx.to_ascii_uppercase()) {
                violations.push(format!(
                    "Blocked telemetry env var in allowlist: {}",
                    env_key
                ));
            }
        }
    }

    if manifest.resource_limits.max_memory_mb == 0
        || manifest.resource_limits.max_memory_mb > policy.max_memory_cap_mb
    {
        violations.push(format!(
            "max_memory_mb ({}) exceeds policy bounds (1..={})",
            manifest.resource_limits.max_memory_mb, policy.max_memory_cap_mb
        ));
    }
    if manifest.resource_limits.max_cpu_pct == 0 || manifest.resource_limits.max_cpu_pct > 100 {
        violations.push("max_cpu_pct must be between 1 and 100".into());
    }

    if manifest.resource_limits.network_mode != "none"
        && !manifest
            .capabilities
            .iter()
            .any(|c| c.eq_ignore_ascii_case("network"))
    {
        violations.push(format!(
            "network_mode='{}' requires explicit 'network' capability",
            manifest.resource_limits.network_mode
        ));
    }

    for wp in &manifest.writable_paths {
        let normal = Path::new(wp).components().collect::<std::path::PathBuf>();
        let system = [
            "/etc", "/usr", "/boot", "/sys", "/proc", "/dev", "/run", "/bin", "/sbin", "/lib",
        ];
        if !normal.is_absolute()
            || normal == Path::new("/")
            || wp.split('/').any(|c| c == "..")
            || system.iter().any(|s| normal.starts_with(s))
        {
            violations.push(format!("Forbidden writable system path: {}", wp));
        }
    }

    if violations.is_empty() {
        let canonical = serde_json::to_vec(manifest).unwrap_or_default();
        Ok(sha256_hex(&canonical))
    } else {
        Err(violations)
    }
}

/// Build an OCI-compatible Linux seccomp-BPF JSON profile with default-deny (`SCMP_ACT_ERRNO`).
pub fn build_seccomp_profile(manifest: &AppRuntimeManifest) -> serde_json::Value {
    let mut allowed: Vec<&str> = vec![
        "read",
        "write",
        "close",
        "fstat",
        "lseek",
        "mmap",
        "mprotect",
        "munmap",
        "brk",
        "rt_sigaction",
        "rt_sigprocmask",
        "rt_sigreturn",
        "futex",
        "clock_gettime",
        "nanosleep",
        "getpid",
        "getuid",
        "getgid",
        "openat",
        "readlinkat",
        "statx",
        "exit",
        "exit_group",
    ];
    let has_net = manifest
        .capabilities
        .iter()
        .any(|c| c.eq_ignore_ascii_case("network"));
    if has_net {
        allowed.extend_from_slice(&[
            "socket",
            "connect",
            "sendto",
            "recvfrom",
            "getsockname",
            "setsockopt",
            "poll",
            "epoll_wait",
        ]);
    }
    json!({
        "defaultAction": "SCMP_ACT_ERRNO",
        "architectures": ["SCMP_ARCH_X86_64", "SCMP_ARCH_AARCH64"],
        "halalAppId": manifest.app_id,
        "networkAllowed": has_net,
        "syscalls": [
            {
                "names": allowed,
                "action": "SCMP_ACT_ALLOW"
            }
        ]
    })
}

/// Build a Linux namespace + cgroup v2 isolation spec from the runtime manifest.
pub fn build_namespace_spec(manifest: &AppRuntimeManifest) -> serde_json::Value {
    let has_net = manifest
        .capabilities
        .iter()
        .any(|c| c.eq_ignore_ascii_case("network"));
    let mut namespaces = vec![
        json!({"type": "pid"}),
        json!({"type": "ipc"}),
        json!({"type": "uts"}),
        json!({"type": "mount"}),
        json!({"type": "user"}),
    ];
    if !has_net {
        namespaces.push(json!({"type": "network"}));
    }
    let mem_bytes = manifest.resource_limits.max_memory_mb * 1024 * 1024;
    let cpu_quota = (manifest.resource_limits.max_cpu_pct as u64) * 1000;
    json!({
        "ociVersion": "1.0.2",
        "appId": manifest.app_id,
        "root": { "readonly": true },
        "process": {
            "noNewPrivileges": true,
            "user": { "uid": 1000, "gid": 1000 },
            "rlimits": [
                {
                    "type": "RLIMIT_NOFILE",
                    "soft": manifest.resource_limits.max_open_files,
                    "hard": manifest.resource_limits.max_open_files
                }
            ]
        },
        "linux": {
            "namespaces": namespaces,
            "resources": {
                "memory": { "limit": mem_bytes },
                "cpu": { "quota": cpu_quota, "period": 100000 }
            }
        },
        "mounts": {
            "readOnly": manifest.read_only_paths,
            "writable": manifest.writable_paths
        }
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IpcMessage {
    pub topic: String,
    pub sender_app: String,
    pub payload: String,
    pub timestamp_unix: u64,
}

#[derive(Default)]
pub struct IpcBroker {
    queues: BTreeMap<String, Vec<IpcMessage>>,
}

impl IpcBroker {
    pub fn new() -> Self {
        Self::default()
    }

    fn has_cap(caps: &[String], required: &str) -> bool {
        caps.iter()
            .any(|c| c == "ipc:*" || c.eq_ignore_ascii_case(required))
    }

    pub fn publish(
        &mut self,
        sender_app: &str,
        caps: &[String],
        topic: &str,
        payload: &str,
    ) -> Result<IpcMessage, String> {
        let req = format!("ipc:publish:{}", topic);
        if !Self::has_cap(caps, &req) {
            return Err(format!(
                "App '{}' lacks capability '{}' to publish",
                sender_app, req
            ));
        }
        let msg = IpcMessage {
            topic: topic.to_string(),
            sender_app: sender_app.to_string(),
            payload: payload.to_string(),
            timestamp_unix: now_unix(),
        };
        self.queues
            .entry(topic.to_string())
            .or_default()
            .push(msg.clone());
        Ok(msg)
    }

    pub fn subscribe(
        &self,
        receiver_app: &str,
        caps: &[String],
        topic: &str,
    ) -> Result<Vec<IpcMessage>, String> {
        let req = format!("ipc:subscribe:{}", topic);
        if !Self::has_cap(caps, &req) {
            return Err(format!(
                "App '{}' lacks capability '{}' to subscribe",
                receiver_app, req
            ));
        }
        Ok(self.queues.get(topic).cloned().unwrap_or_default())
    }
}

/// Validates the manifest and runs the entrypoint in the sandbox, capturing
/// its output. If the kernel cannot isolate it, the program does not start.
#[cfg(target_os = "linux")]
pub fn run_isolated(
    manifest: &AppRuntimeManifest,
    policy: &RuntimePolicy,
) -> Result<(i32, String, String), String> {
    let launch = grants::prepare(manifest, policy, &grants::LaunchOptions::default())?;
    let out = launch.output()?;
    Ok((
        sandbox::exit_code(out.status),
        String::from_utf8_lossy(&out.stdout).to_string(),
        String::from_utf8_lossy(&out.stderr).to_string(),
    ))
}

#[cfg(not(target_os = "linux"))]
pub fn run_isolated(
    _manifest: &AppRuntimeManifest,
    _policy: &RuntimePolicy,
) -> Result<(i32, String, String), String> {
    Err("Isolation needs Linux namespaces; refusing to run without them".into())
}

pub fn load_manifest(path: &Path) -> Result<AppRuntimeManifest, String> {
    let raw = fs::read_to_string(path).map_err(|e| format!("Read manifest: {}", e))?;
    serde_json::from_str(&raw).map_err(|e| format!("Parse manifest: {}", e))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;

    fn sample_manifest() -> AppRuntimeManifest {
        AppRuntimeManifest {
            app_id: "org.halalos.quran".into(),
            version: "2.0.0".into(),
            entrypoint: "echo".into(),
            args: vec!["salaam".into()],
            capabilities: vec!["local_storage".into(), "ipc:publish:adhan".into()],
            env_allowlist: vec!["LANG".into()],
            resource_limits: ResourceLimits {
                max_memory_mb: 256,
                max_cpu_pct: 40,
                max_open_files: 128,
                network_mode: "none".into(),
            },
            read_only_paths: vec!["/usr".into()],
            writable_paths: vec!["/tmp/quran".into()],
            run_as_root: false,
        }
    }

    #[test]
    fn valid_manifest_produces_deterministic_digest() {
        let m = sample_manifest();
        let p = RuntimePolicy::default();
        let d1 = validate_manifest(&m, &p).unwrap();
        let d2 = validate_manifest(&m, &p).unwrap();
        assert_eq!(d1.len(), 64);
        assert_eq!(d1, d2);
    }

    #[test]
    fn rejects_denied_capabilities_telemetry_env_and_excess_memory() {
        let mut m = sample_manifest();
        m.capabilities.push("CAP_SYS_ADMIN".into());
        m.env_allowlist.push("TELEMETRY_ENDPOINT".into());
        m.resource_limits.max_memory_mb = 99999;
        m.resource_limits.network_mode = "bridge".into();
        m.run_as_root = true;
        m.writable_paths.push("/etc".into());
        let errs = validate_manifest(&m, &RuntimePolicy::default()).unwrap_err();
        assert!(errs.len() >= 5);
    }

    #[test]
    fn seccomp_omits_socket_without_network_cap() {
        let mut m = sample_manifest();
        let prof_no_net = build_seccomp_profile(&m);
        let names = prof_no_net["syscalls"][0]["names"].as_array().unwrap();
        assert!(!names.iter().any(|v| v == "socket"));
        assert_eq!(prof_no_net["defaultAction"], "SCMP_ACT_ERRNO");

        m.capabilities.push("network".into());
        let prof_net = build_seccomp_profile(&m);
        let names_net = prof_net["syscalls"][0]["names"].as_array().unwrap();
        assert!(names_net.iter().any(|v| v == "socket"));
    }

    #[test]
    fn namespace_spec_isolates_network_and_sets_cgroup_limits() {
        let m = sample_manifest();
        let spec = build_namespace_spec(&m);
        let ns = spec["linux"]["namespaces"].as_array().unwrap();
        assert!(ns.iter().any(|n| n["type"] == "network"));
        assert_eq!(
            spec["linux"]["resources"]["memory"]["limit"],
            256 * 1024 * 1024
        );
        assert_eq!(spec["process"]["noNewPrivileges"], true);
    }

    #[test]
    fn ipc_broker_enforces_topic_capabilities() {
        let mut broker = IpcBroker::new();
        assert!(broker.publish("evil-app", &[], "adhan", "fake").is_err());
        broker
            .publish(
                "islamic-svc",
                &["ipc:publish:adhan".into()],
                "adhan",
                "Dhuhr",
            )
            .unwrap();
        assert!(broker
            .subscribe("evil-app", &["ipc:subscribe:other".into()], "adhan")
            .is_err());
        let msgs = broker
            .subscribe("desktop", &["ipc:subscribe:adhan".into()], "adhan")
            .unwrap();
        assert_eq!(msgs.len(), 1);
        assert_eq!(msgs[0].payload, "Dhuhr");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn run_isolated_strips_unlisted_env_vars() {
        if let Err(e) = sandbox::probe() {
            eprintln!("SKIPPED: this kernel cannot isolate processes: {}", e);
            return;
        }
        let data = env::temp_dir().join(format!("halal-rt-unit-{}", std::process::id()));
        env::set_var("HALAL_APP_DATA_DIR", &data);
        env::set_var("HALAL_SECRET_LEAK_TEST", "SHOULD_NOT_APPEAR");
        let (entry, args) = if cfg!(windows) {
            (
                "cmd",
                vec![
                    "/C".into(),
                    "echo".into(),
                    "%HALAL_RUNTIME%:%HALAL_SECRET_LEAK_TEST%".into(),
                ],
            )
        } else {
            (
                "sh",
                vec![
                    "-c".into(),
                    "echo $HALAL_RUNTIME:$HALAL_SECRET_LEAK_TEST".into(),
                ],
            )
        };
        let mut m = sample_manifest();
        m.entrypoint = entry.into();
        m.writable_paths.clear();
        m.args = args;
        m.env_allowlist.push("SystemRoot".into());
        let (code, stdout, _) = run_isolated(&m, &RuntimePolicy::default()).unwrap();
        assert_eq!(code, 0);
        assert!(stdout.contains("2.0.0"));
        assert!(!stdout.contains("SHOULD_NOT_APPEAR"));
        let _ = fs::remove_dir_all(data);
    }
}
