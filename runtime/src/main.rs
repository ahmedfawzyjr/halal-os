//! Halal Runtime (Layer 2 — v2.0)
//! Capability-based application runtime featuring:
//!   - Manifest & security policy validator (deterministic SHA-256 policy digest)
//!   - OCI Linux seccomp-BPF JSON generator (default-deny, optional network syscalls)
//!   - Linux namespace + cgroup v2 resource spec generator
//!   - Capability-scoped in-memory IPC broker (`ipc:publish:<topic>` / `ipc:subscribe:<topic>`)
//!   - Isolated subprocess runner (`env_clear()` + allowlist injection)

use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fs;
use std::path::Path;
use std::process::Command;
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
        let bad = wp == "/" || wp == "/etc" || wp == "/usr" || wp == "/boot" || wp == "/sys";
        if bad {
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

/// Validate manifest and run entrypoint with cleared environment + allowlist-only injection.
pub fn run_isolated(
    manifest: &AppRuntimeManifest,
    policy: &RuntimePolicy,
) -> Result<(i32, String, String), String> {
    validate_manifest(manifest, policy).map_err(|errs| errs.join("; "))?;

    let mut cmd = Command::new(&manifest.entrypoint);
    cmd.args(&manifest.args);
    cmd.env_clear();
    for key in &manifest.env_allowlist {
        if let Ok(val) = env::var(key) {
            cmd.env(key, val);
        }
    }
    cmd.env("HALAL_RUNTIME", "2.0.0");
    cmd.env("HALAL_APP_ID", &manifest.app_id);
    cmd.env("HALAL_CAPS", manifest.capabilities.join(","));

    let out = cmd
        .output()
        .map_err(|e| format!("Failed to spawn '{}': {}", manifest.entrypoint, e))?;
    Ok((
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).to_string(),
        String::from_utf8_lossy(&out.stderr).to_string(),
    ))
}

fn load_manifest(path: &Path) -> Result<AppRuntimeManifest, String> {
    let raw = fs::read_to_string(path).map_err(|e| format!("Read manifest: {}", e))?;
    serde_json::from_str(&raw).map_err(|e| format!("Parse manifest: {}", e))
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        println!(
            "halal-runtime v2.0.0 — --validate | --seccomp | --namespace-spec | --run | --ipc-smoke | --status"
        );
        return;
    }
    let policy = RuntimePolicy::default();
    let res: Result<(), String> = match args[1].as_str() {
        "--validate" if args.len() >= 3 => {
            let m = load_manifest(Path::new(&args[2])).unwrap_or_else(|e| {
                eprintln!("Error: {}", e);
                std::process::exit(1);
            });
            match validate_manifest(&m, &policy) {
                Ok(digest) => {
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&json!({
                            "valid": true,
                            "app_id": m.app_id,
                            "version": m.version,
                            "policy_digest": digest
                        }))
                        .unwrap()
                    );
                    Ok(())
                }
                Err(errs) => {
                    eprintln!(
                        "{}",
                        serde_json::to_string_pretty(&json!({
                            "valid": false,
                            "violations": errs
                        }))
                        .unwrap()
                    );
                    std::process::exit(2);
                }
            }
        }
        "--seccomp" if args.len() >= 3 => load_manifest(Path::new(&args[2])).map(|m| {
            println!(
                "{}",
                serde_json::to_string_pretty(&build_seccomp_profile(&m)).unwrap()
            );
        }),
        "--namespace-spec" if args.len() >= 3 => load_manifest(Path::new(&args[2])).map(|m| {
            println!(
                "{}",
                serde_json::to_string_pretty(&build_namespace_spec(&m)).unwrap()
            );
        }),
        "--run" if args.len() >= 3 => load_manifest(Path::new(&args[2])).and_then(|m| {
            let (code, stdout, stderr) = run_isolated(&m, &policy)?;
            print!("{}", stdout);
            eprint!("{}", stderr);
            if code != 0 {
                std::process::exit(code);
            }
            Ok(())
        }),
        "--ipc-smoke" => {
            let mut broker = IpcBroker::new();
            let pub_caps = vec!["ipc:publish:adhan".to_string()];
            let sub_caps = vec!["ipc:subscribe:adhan".to_string()];
            let denied = broker.publish("untrusted", &[], "adhan", "spoof");
            assert!(denied.is_err());
            broker
                .publish("halal-islamic", &pub_caps, "adhan", "Fajr 05:15")
                .and_then(|_| broker.subscribe("halal-desktop", &sub_caps, "adhan"))
                .map(|msgs| {
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&json!({
                            "ipc_ok": true,
                            "untrusted_denied": true,
                            "delivered": msgs.len(),
                            "sample": msgs[0].payload
                        }))
                        .unwrap()
                    );
                })
        }
        "--status" => {
            println!(
                "halal-runtime v2.0.0 | Layer 2 Sandbox | DefaultDeny=seccomp+namespaces | NonRoot={}",
                policy.require_non_root
            );
            Ok(())
        }
        _ => Err("Unknown command or missing arguments".into()),
    };
    if let Err(e) = res {
        eprintln!("Error: {}", e);
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn run_isolated_strips_unlisted_env_vars() {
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
        m.args = args;
        m.env_allowlist.push("SystemRoot".into());
        let (code, stdout, _) = run_isolated(&m, &RuntimePolicy::default()).unwrap();
        assert_eq!(code, 0);
        assert!(stdout.contains("2.0.0"));
        assert!(!stdout.contains("SHOULD_NOT_APPEAR"));
    }
}
