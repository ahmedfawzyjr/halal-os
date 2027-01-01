//! Commands for live protection, the app firewall and the app launcher.

use crate::behaviour::{analyze_processes, GuardAction, GuardLimits, RansomwareGuard, Severity};
use crate::firewall::{self, AppPolicy, Destination, Mode, Policies};
use crate::launch::{self, LaunchRequest};
use crate::mounts::{is_removable, MountWatcher};
use crate::procfs::{self, Process};
use crate::realtime::{inspect, inspect_tree, Alert, Response, Watcher, Work};
use crate::{
    default_rules, digest_rule, flag_val, now_unix, parse_yara_file, units, PermissionStore,
    YaraRule,
};
use serde::Serialize;
use serde_json::json;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

pub const HELP: &str = "\
Live protection:
  --realtime DIR... [--removable] [--report-only] [--quarantine-heuristic]
                    [--quarantine-dir D] [--rules F] [--malware-list F] [--seconds N]
  --watch-mounts    [--all-mounts] (same options as --realtime)
  --ransomware-guard DIR... [--action report|stop|kill] [--files N] [--window S]
  --processes | --connections | --traffic [--seconds N]
  --protection-install DIR... | --schedule-install DIR [--cron EXPR] | --protection-remove
                    [--target-root R] [--binary B]
App permissions:
  --launch MANIFEST [--perm-db F] [--firewall-db F] [--launch-log F] [--run-as UID]
  --perm-review | --privacy | --perm-log
  --flatpak-apply APP [--system] [--dry-run]
Firewall:
  --app-firewall-set APP deny|allow-listed|block-listed [--dest NET[:PORT]]... [--uid N]
  --app-firewall-remove APP | --app-firewall-list | --app-firewall-apply [--dry-run]
  --geo-block CC,CC [--geo-db F]... [--apply] | --geo-unblock";

const DEFAULT_BINARY: &str = "/usr/local/bin/halal-security";
/// Installed by Debian's tor-geoipdb package.
const GEO_DATABASES: [&str; 2] = ["/usr/share/tor/geoip", "/usr/share/tor/geoip6"];

/// Options that are followed by a value.
const VALUE_FLAGS: &[&str] = &[
    "--quarantine-dir",
    "--rules",
    "--malware-list",
    "--seconds",
    "--action",
    "--files",
    "--window",
    "--target-root",
    "--binary",
];

/// Arguments after the command that are neither options nor their values.
fn operands(args: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = args[2..].iter();
    while let Some(a) = rest.next() {
        if VALUE_FLAGS.contains(&a.as_str()) {
            rest.next();
        } else if !a.starts_with("--") {
            out.push(a.clone());
        }
    }
    out
}

fn has(args: &[String], flag: &str) -> bool {
    args.iter().any(|a| a == flag)
}

fn values(args: &[String], flag: &str) -> Vec<String> {
    args.windows(2)
        .filter(|w| w[0] == flag)
        .map(|w| w[1].clone())
        .collect()
}

fn number<T: std::str::FromStr>(args: &[String], flag: &str) -> Result<Option<T>, String> {
    match flag_val(args, flag) {
        None if has(args, flag) => Err(format!("{} needs a value", flag)),
        None => Ok(None),
        Some(v) => v
            .parse()
            .map(Some)
            .map_err(|_| format!("{} needs a number, not '{}'", flag, v)),
    }
}

fn path_or(args: &[String], flag: &str, default: &str) -> PathBuf {
    flag_val(args, flag)
        .unwrap_or_else(|| default.into())
        .into()
}

fn print_json(value: &impl Serialize) -> Result<(), String> {
    println!(
        "{}",
        serde_json::to_string_pretty(value).map_err(|e| e.to_string())?
    );
    Ok(())
}

/// Rules from `--rules` or the built-in ones, plus the `--malware-list`.
pub fn load_rules(args: &[String]) -> Result<Vec<YaraRule>, String> {
    let read = |p: &str| fs::read_to_string(p).map_err(|e| format!("{}: {}", p, e));
    let mut rules = match flag_val(args, "--rules") {
        Some(p) => {
            let rules = parse_yara_file(&read(&p)?);
            if rules.is_empty() {
                return Err(format!("{} has no usable rules", p));
            }
            rules
        }
        None => default_rules(),
    };
    if let Some(p) = flag_val(args, "--malware-list") {
        rules.push(digest_rule(&read(&p)?).map_err(|e| format!("{}: {}", p, e))?);
    }
    Ok(rules)
}

/// Runs the command if it is one of this module's.
pub fn run(args: &[String]) -> Option<Result<i32, String>> {
    let done = |r: Result<(), String>| Some(r.map(|_| 0));
    match args[1].as_str() {
        "--realtime" => done(realtime(args, operands(args))),
        "--watch-mounts" => done(realtime(args, Vec::new())),
        "--ransomware-guard" => done(ransomware_guard(args)),
        "--processes" => Some(processes()),
        "--connections" => done(print_json(&procfs::connections())),
        "--traffic" => done(traffic(args)),
        "--schedule-scan" | "--schedule-install" if args.len() >= 3 => done(schedule(args)),
        "--protection-install" => done(
            units::install_protection(
                &path_or(args, "--target-root", "/"),
                &operands(args),
                &flag_val(args, "--binary").unwrap_or_else(|| DEFAULT_BINARY.into()),
            )
            .and_then(|p| print_json(&p)),
        ),
        "--protection-remove" => {
            done(units::remove(&path_or(args, "--target-root", "/")).and_then(|p| print_json(&p)))
        }
        "--launch" if args.len() >= 3 => Some(launch_app(args)),
        "--perm-review" => done(review(args).and_then(|r| print_json(&r))),
        "--perm-log" => done(
            launch::read_log(&path_or(args, "--launch-log", LAUNCH_LOG))
                .and_then(|l| print_json(&l)),
        ),
        "--privacy" => done(privacy(args)),
        "--flatpak-apply" if args.len() >= 3 => done(flatpak_apply(args)),
        "--app-firewall-set" if args.len() >= 4 => done(firewall_set(args)),
        "--app-firewall-remove" if args.len() >= 3 => done(firewall_remove(args)),
        "--app-firewall-list" => done(policies(args).and_then(|p| print_json(&p))),
        "--app-firewall-apply" => done(firewall_apply(args)),
        "--geo-block" if args.len() >= 3 => done(geo_block(args)),
        "--geo-unblock" => done(firewall::geo_unblock()),
        "--wireguard-config" if args.len() >= 4 => done(
            crate::vpn::config(&args[2], &args[3], has(args, "--generate-key"))
                .map(|c| print!("{}", c)),
        ),
        _ => None,
    }
}

const LAUNCH_LOG: &str = "halal_launch_log.jsonl";
const PERMISSIONS: &str = "halal_permissions.json";
const FIREWALL: &str = "halal_app_firewall.json";

fn response(args: &[String]) -> Response {
    Response {
        quarantine_dir: (!has(args, "--report-only"))
            .then(|| path_or(args, "--quarantine-dir", "halal_quarantine")),
        quarantine_heuristic: has(args, "--quarantine-heuristic"),
    }
}

fn report(alerts: &[Alert]) -> Result<(), String> {
    for a in alerts {
        println!("{}", serde_json::to_string(a).map_err(|e| e.to_string())?);
    }
    Ok(())
}

/// Scans new files in `dirs`, and new media if asked to or if there is no
/// directory to watch. Prints one JSON object per line.
fn realtime(args: &[String], dirs: Vec<String>) -> Result<(), String> {
    if dirs.is_empty() && args[1] == "--realtime" {
        return Err("Name at least one directory to watch".into());
    }
    let rules = load_rules(args)?;
    let response = response(args);
    if let Some(q) = &response.quarantine_dir {
        use std::os::unix::fs::DirBuilderExt;
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(q)
            .map_err(|e| format!("{}: {}", q.display(), e))?;
    }
    let exclude = response
        .quarantine_dir
        .as_ref()
        .and_then(|q| q.canonicalize().ok());
    let end = number::<u64>(args, "--seconds")?.map(|s| Instant::now() + Duration::from_secs(s));
    let roots: Vec<PathBuf> = dirs.iter().map(PathBuf::from).collect();
    let mut watcher = Watcher::new(&roots, exclude)?;
    let media = dirs.is_empty() || has(args, "--removable");
    let mut mounts = media.then(MountWatcher::new).transpose()?;
    let wanted = |m: &crate::mounts::Mount| {
        has(args, "--all-mounts") || is_removable(Path::new("/sys"), &m.device)
    };
    let scan_medium = |m: &crate::mounts::Mount| -> Result<(), String> {
        let (scanned, alerts) = inspect_tree(&m.point, &rules, &response, "removable");
        report(&alerts)?;
        eprintln!(
            "[halalguard] {}: {} file(s) scanned, {} finding(s)",
            m.point.display(),
            scanned,
            alerts.len()
        );
        Ok(())
    };
    eprintln!(
        "[halalguard] watching {} folder(s){}",
        watcher.watched(),
        if media { " and new media" } else { "" }
    );
    if let Some(m) = &mounts {
        for m in m
            .current()
            .iter()
            .filter(|m| is_removable(Path::new("/sys"), &m.device))
        {
            scan_medium(m)?;
        }
    }
    while end.is_none_or(|e| Instant::now() < e) {
        for work in watcher.wait(Duration::from_millis(200))? {
            match work {
                Work::File(path) => match inspect(&path, &rules, &response, "realtime") {
                    Ok(alerts) => report(&alerts)?,
                    // Temporary files often vanish before they are scanned.
                    Err(e) if path.symlink_metadata().is_ok() => {
                        eprintln!("[halalguard] not scanned: {}", e)
                    }
                    Err(_) => {}
                },
                Work::RescanAll => {
                    eprintln!("[halalguard] too many changes at once, scanning everything");
                    for r in &roots {
                        report(&inspect_tree(r, &rules, &response, "realtime").1)?;
                    }
                }
            }
        }
        if let Some(w) = &mut mounts {
            for m in w.wait(Duration::ZERO)?.iter().filter(|m| wanted(m)) {
                scan_medium(m)?;
            }
        }
    }
    Ok(())
}

fn ransomware_guard(args: &[String]) -> Result<(), String> {
    let dirs: Vec<PathBuf> = operands(args).iter().map(PathBuf::from).collect();
    if dirs.is_empty() {
        return Err("Name at least one directory to guard".into());
    }
    let mut limits = GuardLimits::default();
    if let Some(n) = number(args, "--files")? {
        limits.files = n;
    }
    if let Some(s) = number(args, "--window")? {
        limits.window = Duration::from_secs(s);
    }
    let action = match flag_val(args, "--action").as_deref() {
        None | Some("stop") => GuardAction::Stop,
        Some("kill") => GuardAction::Kill,
        Some("report") => GuardAction::Report,
        Some(o) => return Err(format!("Unknown action '{}'", o)),
    };
    let end = number::<u64>(args, "--seconds")?.map(|s| Instant::now() + Duration::from_secs(s));
    let mut guard = RansomwareGuard::new(&dirs, limits, action)?;
    eprintln!("[halalguard] ransomware guard active");
    while end.is_none_or(|e| Instant::now() < e) {
        for alert in guard.wait(Duration::from_millis(500))? {
            println!(
                "{}",
                serde_json::to_string(&alert).map_err(|e| e.to_string())?
            );
        }
    }
    Ok(())
}

/// Exit code 2 if there is a strong sign of malware.
fn processes() -> Result<i32, String> {
    let found = analyze_processes(&procfs::processes(), &procfs::connections());
    print_json(&found)?;
    let high = found.iter().any(|f| f.severity == Severity::High);
    Ok(if high { 2 } else { 0 })
}

#[derive(Serialize)]
struct ProcessTraffic {
    process: Option<Process>,
    connections: usize,
    peers: Vec<String>,
    sent_bytes: u64,
    received_bytes: u64,
}

/// What each process sent and received over TCP during the given time.
fn traffic(args: &[String]) -> Result<(), String> {
    let seconds = number(args, "--seconds")?.unwrap_or(2u64);
    let before = procfs::tcp_counters()?;
    let interfaces = procfs::interface_totals();
    let end = Instant::now() + Duration::from_secs(seconds);
    // Connections that end in between keep the last values that were seen.
    let mut last = before.clone();
    let mut owners = BTreeMap::new();
    loop {
        for c in procfs::connections() {
            if c.socket.protocol == "tcp" && c.socket.is_connected() && c.socket.inode != 0 {
                owners.insert(c.socket.inode, c);
            }
        }
        last.extend(procfs::tcp_counters()?);
        let left = end.saturating_duration_since(Instant::now());
        if left.is_zero() {
            break;
        }
        std::thread::sleep(left.min(Duration::from_millis(250)));
    }
    let mut out: BTreeMap<Option<i32>, ProcessTraffic> = BTreeMap::new();
    for (inode, (sent, received)) in &last {
        let (sent0, received0) = before.get(inode).copied().unwrap_or((0, 0));
        let Some(c) = owners.get(inode) else { continue };
        let entry = out
            .entry(c.process.as_ref().map(|p| p.pid))
            .or_insert_with(|| ProcessTraffic {
                process: c.process.clone(),
                connections: 0,
                peers: Vec::new(),
                sent_bytes: 0,
                received_bytes: 0,
            });
        entry.connections += 1;
        let peer = format!("{}:{}", c.socket.remote_ip, c.socket.remote_port);
        if !entry.peers.contains(&peer) {
            entry.peers.push(peer);
        }
        entry.sent_bytes += sent.saturating_sub(sent0);
        entry.received_bytes += received.saturating_sub(received0);
    }
    let mut processes: Vec<ProcessTraffic> = out.into_values().collect();
    processes.sort_by_key(|p| std::cmp::Reverse(p.sent_bytes + p.received_bytes));
    let totals: Vec<_> = procfs::interface_totals()
        .into_iter()
        .map(|now| {
            let old = interfaces.iter().find(|i| i.interface == now.interface);
            json!({
                "interface": now.interface,
                "received_bytes": now.received_bytes - old.map_or(0, |o| o.received_bytes.min(now.received_bytes)),
                "sent_bytes": now.sent_bytes - old.map_or(0, |o| o.sent_bytes.min(now.sent_bytes)),
            })
        })
        .collect();
    print_json(&json!({
        "seconds": seconds,
        "tcp_by_process": processes,
        "interfaces": totals,
    }))
}

fn schedule(args: &[String]) -> Result<(), String> {
    let calendar = flag_val(args, "--cron").unwrap_or_else(|| "daily".into());
    let binary = flag_val(args, "--binary").unwrap_or_else(|| DEFAULT_BINARY.into());
    if args[1] == "--schedule-scan" {
        let (service, timer) = units::scan_units(&args[2], &calendar, &binary)?;
        print!(
            "# halalguard-scan.timer\n{}\n# halalguard-scan.service\n{}",
            timer, service
        );
        return Ok(());
    }
    let root = path_or(args, "--target-root", "/");
    print_json(&units::install_scan(&root, &args[2], &calendar, &binary)?)
}

fn launch_app(args: &[String]) -> Result<i32, String> {
    launch::run(&LaunchRequest {
        manifest: args[2].clone().into(),
        permissions: path_or(args, "--perm-db", PERMISSIONS),
        firewall: path_or(args, "--firewall-db", FIREWALL),
        log: path_or(args, "--launch-log", LAUNCH_LOG),
        run_as: number(args, "--run-as")?,
    })
}

fn review(args: &[String]) -> Result<Vec<launch::ReviewItem>, String> {
    let store = PermissionStore::load_strict(&path_or(args, "--perm-db", PERMISSIONS))?;
    let log = launch::read_log(&path_or(args, "--launch-log", LAUNCH_LOG))?;
    Ok(launch::review(&store, &log, now_unix()))
}

/// Grants, recent use, and who has a camera or microphone open right now.
fn privacy(args: &[String]) -> Result<(), String> {
    let users = |wanted: fn(&str) -> bool| -> Vec<Process> {
        procfs::processes()
            .into_iter()
            .filter(|p| {
                procfs::open_files(p.pid)
                    .iter()
                    .any(|f| wanted(&f.to_string_lossy()))
            })
            .collect()
    };
    let log = launch::read_log(&path_or(args, "--launch-log", LAUNCH_LOG))?;
    let recent: Vec<_> = log.iter().rev().take(20).collect();
    print_json(&json!({
        "permissions": review(args)?,
        "camera_open_in": users(|f| f.starts_with("/dev/video")),
        // With PipeWire this is the sound server, which hands the sound on.
        "microphone_open_in": users(|f| f.starts_with("/dev/snd/pcm") && f.ends_with('c')),
        "recent_launches": recent,
    }))
}

fn flatpak_apply(args: &[String]) -> Result<(), String> {
    let app = &args[2];
    let valid = app.split('.').count() >= 3
        && !app.starts_with('-')
        && app
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c));
    if !valid {
        return Err(format!("'{}' is not a flatpak app id", app));
    }
    let store = PermissionStore::load_strict(&path_or(args, "--perm-db", PERMISSIONS))?;
    let options = launch::flatpak_overrides(&store, app, now_unix());
    if has(args, "--dry-run") {
        return print_json(&options);
    }
    let scope = if has(args, "--system") {
        "--system"
    } else {
        "--user"
    };
    let status = Command::new("flatpak")
        .args(["override", scope])
        .args(&options)
        .arg(app)
        .status()
        .map_err(|e| format!("Cannot run flatpak: {}", e))?;
    if !status.success() {
        return Err("flatpak refused the permissions".into());
    }
    println!("Applied {} permission(s) to {}", options.len(), app);
    Ok(())
}

fn firewall_db(args: &[String]) -> PathBuf {
    path_or(args, "--firewall-db", FIREWALL)
}

fn policies(args: &[String]) -> Result<Policies, String> {
    Policies::load(&firewall_db(args))
}

fn firewall_set(args: &[String]) -> Result<(), String> {
    let mode = match args[3].as_str() {
        "deny" => Mode::Deny,
        "allow-listed" => Mode::AllowListed,
        "block-listed" => Mode::BlockListed,
        o => return Err(format!("Unknown mode '{}'", o)),
    };
    let destinations = values(args, "--dest")
        .iter()
        .map(|d| Destination::parse(d))
        .collect::<Result<_, _>>()?;
    let mut all = policies(args)?;
    let policy = AppPolicy {
        mode,
        destinations,
        uid: number(args, "--uid")?,
    };
    all.set(&args[2], policy)?;
    all.save(&firewall_db(args))?;
    println!("Saved. Load the rules with --app-firewall-apply.");
    Ok(())
}

fn firewall_remove(args: &[String]) -> Result<(), String> {
    let mut all = policies(args)?;
    if all.apps.remove(&args[2]).is_none() {
        return Err(format!("There are no rules for '{}'", args[2]));
    }
    all.save(&firewall_db(args))?;
    println!("Removed. Load the rules with --app-firewall-apply.");
    Ok(())
}

fn firewall_apply(args: &[String]) -> Result<(), String> {
    let all = policies(args)?;
    if has(args, "--dry-run") {
        print!("{}", all.ruleset(firewall::cgroup_of)?);
        return Ok(());
    }
    firewall::apply(&all)?;
    println!("Applied rules for {} app(s).", all.apps.len());
    Ok(())
}

fn geo_block(args: &[String]) -> Result<(), String> {
    let countries: Vec<String> = args[2].split(',').map(str::to_string).collect();
    let mut files: Vec<PathBuf> = values(args, "--geo-db").iter().map(Into::into).collect();
    if files.is_empty() {
        files = GEO_DATABASES.iter().map(PathBuf::from).collect();
        if !files.iter().all(|f| f.exists()) {
            return Err("No country database. Install tor-geoipdb or pass --geo-db FILE.".into());
        }
    }
    let rules = firewall::geo_ruleset(&files, &countries)?;
    if !has(args, "--apply") {
        print!("{}", rules);
        return Ok(());
    }
    firewall::run_nft(&rules)?;
    println!("Blocked {}.", countries.join(", "));
    Ok(())
}
