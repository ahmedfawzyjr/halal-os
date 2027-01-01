//! Command line for the Halal Runtime.

use halal_runtime::{
    build_namespace_spec, build_seccomp_profile, load_manifest, validate_manifest,
    AppRuntimeManifest, IpcBroker, RuntimePolicy,
};
use serde_json::json;
use std::env;
use std::path::Path;

#[cfg(target_os = "linux")]
fn run_in_sandbox(m: &AppRuntimeManifest, policy: &RuntimePolicy) -> Result<i32, String> {
    use halal_runtime::{grants, sandbox};
    let launch = grants::prepare(m, policy, &grants::LaunchOptions::default())?;
    for warning in launch.warnings() {
        eprintln!("Warning: {}", warning);
    }
    launch.status().map(sandbox::exit_code)
}

#[cfg(target_os = "linux")]
fn sandbox_plan(
    m: &AppRuntimeManifest,
    policy: &RuntimePolicy,
) -> Result<serde_json::Value, String> {
    use halal_runtime::grants;
    Ok(grants::prepare(m, policy, &grants::LaunchOptions::default())?.describe())
}

#[cfg(target_os = "linux")]
fn sandbox_probe() -> Result<serde_json::Value, String> {
    halal_runtime::sandbox::probe()
}

#[cfg(not(target_os = "linux"))]
fn run_in_sandbox(_: &AppRuntimeManifest, _: &RuntimePolicy) -> Result<i32, String> {
    Err("Isolation needs Linux namespaces; refusing to run without them".into())
}

#[cfg(not(target_os = "linux"))]
fn sandbox_plan(_: &AppRuntimeManifest, _: &RuntimePolicy) -> Result<serde_json::Value, String> {
    Err("Isolation needs Linux namespaces".into())
}

#[cfg(not(target_os = "linux"))]
fn sandbox_probe() -> Result<serde_json::Value, String> {
    Err("Isolation needs Linux namespaces".into())
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        println!(
            "halal-runtime v2.1.0 — --validate | --seccomp | --namespace-spec | --sandbox-plan | --sandbox-probe | --run | --ipc-smoke | --status"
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
            let code = run_in_sandbox(&m, &policy)?;
            if code != 0 {
                std::process::exit(code);
            }
            Ok(())
        }),
        "--sandbox-plan" if args.len() >= 3 => load_manifest(Path::new(&args[2]))
            .and_then(|m| sandbox_plan(&m, &policy))
            .map(|plan| println!("{}", serde_json::to_string_pretty(&plan).unwrap())),
        "--sandbox-probe" => {
            sandbox_probe().map(|p| println!("{}", serde_json::to_string_pretty(&p).unwrap()))
        }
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
                "halal-runtime v2.1.0 | Layer 2 Sandbox | DefaultDeny=seccomp+namespaces | NonRoot={}",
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
