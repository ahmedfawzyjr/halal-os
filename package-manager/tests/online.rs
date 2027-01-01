//! End-to-end tests: the real binary against real HTTP and HTTPS servers.

use serde_json::Value;
use std::collections::BTreeSet;
use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const BIN: &str = env!("CARGO_BIN_EXE_halalpkg");

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let p = std::env::temp_dir().join(format!("halalpkg-it-{}-{}", name, std::process::id()));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        Self(p)
    }
    fn join(&self, s: &str) -> PathBuf {
        self.0.join(s)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[derive(Default)]
struct Stats {
    active: AtomicUsize,
    peak: AtomicUsize,
    paths: Mutex<Vec<String>>,
}

struct Server {
    url: String,
    stats: Arc<Stats>,
}

fn respond<S: Read + Write>(mut stream: S, dir: &Path, delay: Duration, stats: &Stats) {
    let mut request = Vec::new();
    let mut byte = [0u8; 1];
    while !request.ends_with(b"\r\n\r\n") {
        match stream.read(&mut byte) {
            Ok(1) => request.push(byte[0]),
            _ => return,
        }
    }
    let text = String::from_utf8_lossy(&request).to_string();
    let path = text.split(' ').nth(1).unwrap_or("/").to_string();
    stats.paths.lock().unwrap().push(path.clone());
    let now = stats.active.fetch_add(1, Ordering::SeqCst) + 1;
    stats.peak.fetch_max(now, Ordering::SeqCst);
    std::thread::sleep(delay);
    let file = dir.join(path.trim_start_matches('/'));
    let (status, body) = match fs::read(file) {
        Ok(b) => ("200 OK", b),
        Err(_) => ("404 Not Found", Vec::new()),
    };
    let head = format!(
        "HTTP/1.1 {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        status,
        body.len()
    );
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(&body);
    let _ = stream.flush();
    stats.active.fetch_sub(1, Ordering::SeqCst);
}

fn serve(dir: &Path, delay: Duration, tls: Option<Arc<rustls::ServerConfig>>) -> Server {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let scheme = if tls.is_some() { "https" } else { "http" };
    let url = format!("{}://{}", scheme, listener.local_addr().unwrap());
    let stats = Arc::new(Stats::default());
    let (dir, shared) = (dir.to_path_buf(), stats.clone());
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let (dir, stats, tls) = (dir.clone(), shared.clone(), tls.clone());
            std::thread::spawn(move || match tls {
                None => respond(stream, &dir, delay, &stats),
                Some(cfg) => {
                    let conn = rustls::ServerConnection::new(cfg).unwrap();
                    let mut s = rustls::StreamOwned::<_, TcpStream>::new(conn, stream);
                    respond(&mut s, &dir, delay, &stats);
                    s.conn.send_close_notify();
                    let _ = s.conn.complete_io(&mut s.sock);
                }
            });
        }
    });
    Server { url, stats }
}

fn command(args: &[&str]) -> Command {
    let mut c = Command::new(BIN);
    c.args(args);
    c
}

fn run(args: &[&str]) -> Output {
    command(args).output().unwrap()
}

fn ok(args: &[&str]) -> String {
    let out = run(args);
    assert!(
        out.status.success(),
        "{:?}: {}",
        args,
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

fn json(out: &Output) -> Value {
    serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|e| panic!("{}: {}", e, String::from_utf8_lossy(&out.stdout)))
}

fn s(p: &Path) -> &str {
    p.to_str().unwrap()
}

/// Builds and signs one package in `repo`.
fn publish(t: &TempDir, repo: &Path, id: &str, version: &str, size: usize, depends: &[&str]) {
    let src = t.join(&format!("src-{}-{}", id, version));
    fs::create_dir_all(src.join("bin")).unwrap();
    let mut noise = vec![0u8; size];
    fs::File::open("/dev/urandom")
        .unwrap()
        .read_exact(&mut noise)
        .unwrap();
    fs::write(src.join("data.bin"), noise).unwrap();
    fs::write(
        src.join("bin/app"),
        format!("#!/bin/sh\necho {}\n", version),
    )
    .unwrap();
    fs::set_permissions(src.join("bin/app"), fs::Permissions::from_mode(0o4755)).unwrap();
    let manifest = t.join("m.json");
    let body = serde_json::json!({
        "id": id, "name": id, "version": version, "depends": depends
    });
    fs::write(&manifest, body.to_string()).unwrap();
    fs::create_dir_all(repo).unwrap();
    let out = repo.join(format!("{}-{}.hpkg", id, version));
    let key = t.join("keys/signing.key");
    ok(&["pack", s(&src), s(&manifest), s(&out), "--key", s(&key)]);
}

fn index(t: &TempDir, repo: &Path) {
    ok(&[
        "repo-index",
        s(repo),
        "--key",
        s(&t.join("keys/signing.key")),
    ]);
}

fn setup(name: &str) -> (TempDir, PathBuf, PathBuf) {
    let t = TempDir::new(name);
    ok(&["keygen", s(&t.join("keys"))]);
    let root = t.join("root");
    fs::create_dir_all(root.join("etc/halalpkg")).unwrap();
    fs::copy(
        t.join("keys/trusted.pub"),
        root.join("etc/halalpkg/trusted.pub"),
    )
    .unwrap();
    let repo = t.join("repo");
    (t, root, repo)
}

fn copy_repo(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for e in fs::read_dir(from).unwrap().flatten() {
        fs::copy(e.path(), to.join(e.file_name())).unwrap();
    }
}

#[test]
fn install_remote_resolves_dependencies_and_reports_json() {
    let (t, root, repo) = setup("remote");
    publish(&t, &repo, "libnoor", "1.0.0", 100, &[]);
    publish(&t, &repo, "quran", "1.2.0", 100, &["libnoor"]);
    publish(&t, &repo, "quran", "1.10.0", 100, &["libnoor"]);
    index(&t, &repo);
    let server = serve(&repo, Duration::ZERO, None);
    let args = [
        "install-remote",
        "quran",
        "--repo",
        &server.url,
        "--root",
        s(&root),
        "--json",
    ];
    let out = run(&args);
    let r = json(&out);
    assert!(out.status.success(), "{}", r);
    assert_eq!(r["ok"], true);
    assert_eq!(r["version"], "1.10.0");
    assert_eq!(r["already_installed"], false);
    assert_eq!(r["packages"][0]["id"], "libnoor");
    assert_eq!(r["packages"][1]["id"], "quran");
    let app = root.join("apps/quran/payload/bin/app");
    // Executable, but the set-uid bit from the package is gone.
    assert_eq!(
        fs::metadata(app).unwrap().permissions().mode() & 0o7777,
        0o755
    );

    let again = json(&run(&args));
    assert_eq!(again["already_installed"], true);
    assert_eq!(again["packages"].as_array().unwrap().len(), 0);

    let missing = run(&[
        "install-remote",
        "nope",
        "--repo",
        &server.url,
        "--root",
        s(&root),
        "--json",
    ]);
    assert!(!missing.status.success());
    assert_eq!(json(&missing)["ok"], false);
    // No private work directory is left behind.
    let left: Vec<_> = fs::read_dir(root.join("var/lib/halalpkg"))
        .unwrap()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with("work-"))
        .collect();
    assert!(left.is_empty());
}

#[test]
fn tampered_index_package_and_foreign_signer_are_refused() {
    let (t, root, repo) = setup("tamper");
    publish(&t, &repo, "app", "1.0.0", 100, &[]);
    index(&t, &repo);
    let try_install = |dir: &Path| {
        let server = serve(dir, Duration::ZERO, None);
        let out = run(&[
            "install-remote",
            "app",
            "--repo",
            &server.url,
            "--root",
            s(&root),
            "--json",
        ]);
        assert!(!out.status.success());
        assert!(!root.join("apps/app").exists());
        json(&out)["error"].as_str().unwrap().to_string()
    };

    let bad_index = t.join("bad-index");
    copy_repo(&repo, &bad_index);
    let text = fs::read_to_string(bad_index.join("repo_index.json")).unwrap();
    fs::write(
        bad_index.join("repo_index.json"),
        text.replace("1.0.0", "9.0.0"),
    )
    .unwrap();
    assert!(try_install(&bad_index).contains("signature is not valid"));

    let bad_date = t.join("bad-date");
    copy_repo(&repo, &bad_date);
    let mut idx: Value = serde_json::from_str(&text).unwrap();
    idx["generated_unix"] = (idx["generated_unix"].as_u64().unwrap() + 999).into();
    fs::write(bad_date.join("repo_index.json"), idx.to_string()).unwrap();
    assert!(try_install(&bad_date).contains("date signature"));

    let bad_pkg = t.join("bad-pkg");
    copy_repo(&repo, &bad_pkg);
    let mut raw = fs::read(bad_pkg.join("app-1.0.0.hpkg")).unwrap();
    let last = raw.len() - 20;
    raw[last] ^= 1;
    fs::write(bad_pkg.join("app-1.0.0.hpkg"), raw).unwrap();
    assert!(try_install(&bad_pkg).contains("SHA-256"));

    // Everything signed, but by a key this root does not trust.
    ok(&["keygen", s(&t.join("other"))]);
    let foreign = t.join("foreign");
    copy_repo(&repo, &foreign);
    ok(&[
        "repo-index",
        s(&foreign),
        "--key",
        s(&t.join("other/signing.key")),
    ]);
    assert!(try_install(&foreign).contains("signature is not valid"));

    // No trusted key at all.
    fs::remove_file(root.join("etc/halalpkg/trusted.pub")).unwrap();
    if !Path::new("/etc/halalpkg/trusted.pub").exists() {
        assert!(try_install(&repo).contains("No trusted repository key"));
    }
}

#[test]
fn a_replayed_old_index_is_refused() {
    let (t, root, repo) = setup("replay");
    publish(&t, &repo, "app", "1.0.0", 10, &[]);
    index(&t, &repo);
    let old = fs::read(repo.join("repo_index.json")).unwrap();
    std::thread::sleep(Duration::from_millis(1100));
    index(&t, &repo);
    let server = serve(&repo, Duration::ZERO, None);
    let args = [
        "update",
        "--check",
        "--repo",
        &server.url,
        "--root",
        s(&root),
        "--json",
    ];
    assert!(run(&args).status.success());
    fs::write(repo.join("repo_index.json"), old).unwrap();
    let out = run(&args);
    assert!(!out.status.success());
    assert!(json(&out)["error"].as_str().unwrap().contains("older"));
}

#[test]
fn mirrors_take_over_when_one_is_down_or_serves_bad_files() {
    let (t, root, repo) = setup("mirrors");
    publish(&t, &repo, "app", "1.0.0", 100, &[]);
    index(&t, &repo);
    let broken = t.join("broken");
    copy_repo(&repo, &broken);
    fs::write(broken.join("app-1.0.0.hpkg"), "not the package").unwrap();
    let bad = serve(&broken, Duration::ZERO, None);
    let good = serve(&repo, Duration::from_millis(150), None);
    let dead = {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        format!("http://{}", l.local_addr().unwrap())
    };
    let repos = ["--repo", &dead, "--repo", &bad.url, "--repo", &good.url];
    let mut args = vec!["install-remote", "app", "--root", s(&root), "--json"];
    args.extend(repos);
    let r = json(&run(&args));
    assert_eq!(r["ok"], true, "{}", r);
    assert_eq!(r["packages"][0]["mirror"], good.url.as_str());
    // The faster mirror was tried first and failed the checksum.
    assert!(bad
        .stats
        .paths
        .lock()
        .unwrap()
        .contains(&"/app-1.0.0.hpkg".to_string()));

    let mut args = vec!["mirror-probe", "--root", s(&root), "--json"];
    args.extend(repos);
    let probes = json(&run(&args));
    assert_eq!(probes[0]["url"], bad.url.as_str());
    assert!(probes[1]["latency_ms"].as_u64().unwrap() >= 150);
    assert_eq!(probes[2]["healthy"], false);
}

#[test]
fn downloads_run_in_parallel() {
    let (t, root, repo) = setup("parallel");
    for i in 0..4 {
        publish(&t, &repo, &format!("dep{}", i), "1.0", 10, &[]);
    }
    publish(
        &t,
        &repo,
        "app",
        "1.0",
        10,
        &["dep0", "dep1", "dep2", "dep3"],
    );
    index(&t, &repo);
    let peak = |jobs: &str, root: &Path| {
        let server = serve(&repo, Duration::from_millis(120), None);
        fs::create_dir_all(root).unwrap();
        let key = t.join("keys/trusted.pub");
        ok(&[
            "install-remote",
            "app",
            "--repo",
            &server.url,
            "--root",
            s(root),
            "--jobs",
            jobs,
            "--pubkey",
            s(&key),
        ]);
        server.stats.peak.load(Ordering::SeqCst)
    };
    assert_eq!(peak("1", &root), 1);
    assert!(peak("4", &t.join("root2")) >= 3);
}

#[test]
fn bandwidth_limit_slows_the_download() {
    let (t, root, repo) = setup("limit");
    publish(&t, &repo, "big", "1.0", 300 * 1024, &[]);
    index(&t, &repo);
    let server = serve(&repo, Duration::ZERO, None);
    let started = Instant::now();
    ok(&[
        "install-remote",
        "big",
        "--repo",
        &server.url,
        "--root",
        s(&root),
        "--limit-kbps",
        "200",
    ]);
    let took = started.elapsed().as_secs_f64();
    // 300 KiB at 200 KiB/s is 1.5 s.
    assert!((1.4..6.0).contains(&took), "took {}", took);
}

#[test]
fn update_finds_and_applies_newer_versions_and_can_roll_back() {
    let (t, root, repo) = setup("update");
    publish(&t, &repo, "app", "1.9.0", 10, &[]);
    publish(&t, &repo, "other", "1.0.0", 10, &[]);
    index(&t, &repo);
    let server = serve(&repo, Duration::ZERO, None);
    ok(&[
        "repo-add",
        "main",
        &server.url,
        "--pubkey",
        s(&t.join("keys/trusted.pub")),
        "--root",
        s(&root),
    ]);
    // From here on the configured repository is used.
    ok(&["install-remote", "app", "--root", s(&root)]);
    ok(&["install-remote", "other", "--root", s(&root)]);
    publish(&t, &repo, "libnew", "1.0.0", 10, &[]);
    publish(&t, &repo, "app", "1.10.0", 10, &["libnew"]);
    index(&t, &repo);

    let check = json(&run(&["update", "--check", "--root", s(&root), "--json"]));
    assert_eq!(check["updates"][0]["available"], "1.10.0");
    assert_eq!(check["applied"], false);
    assert!(!root.join("apps/libnew").exists());

    let done = json(&run(&["update", "--root", s(&root), "--json"]));
    assert_eq!(done["updates"].as_array().unwrap().len(), 1);
    assert_eq!(done["packages"][0]["id"], "libnew");
    assert_eq!(done["packages"][1]["previous_version"], "1.9.0");
    let app = root.join("apps/app/payload/bin/app");
    assert!(fs::read_to_string(&app).unwrap().contains("1.10.0"));
    let none = json(&run(&["update", "--root", s(&root), "--json"]));
    assert_eq!(none["updates"].as_array().unwrap().len(), 0);

    ok(&["rollback", "app", "--root", s(&root)]);
    assert!(fs::read_to_string(&app).unwrap().contains("1.9.0"));
}

fn tls_config(t: &TempDir) -> (Arc<rustls::ServerConfig>, PathBuf) {
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let cert = rcgen::generate_simple_self_signed(vec!["127.0.0.1".to_string()]).unwrap();
    let pem = t.join("ca.pem");
    fs::write(&pem, cert.cert.pem()).unwrap();
    let key = rustls::pki_types::PrivateKeyDer::Pkcs8(cert.signing_key.serialize_der().into());
    let cfg = rustls::ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(vec![cert.cert.der().clone()], key)
        .unwrap();
    (Arc::new(cfg), pem)
}

#[test]
fn https_works_with_a_trusted_certificate_and_fails_without() {
    let (t, root, repo) = setup("https");
    publish(&t, &repo, "app", "1.0", 50_000, &[]);
    index(&t, &repo);
    let (cfg, pem) = tls_config(&t);
    let server = serve(&repo, Duration::ZERO, Some(cfg));
    assert!(server.url.starts_with("https://"));
    let base = [
        "install-remote",
        "app",
        "--repo",
        &server.url,
        "--root",
        s(&root),
        "--json",
    ];
    let untrusted = run(&base);
    assert!(!untrusted.status.success());
    assert!(!root.join("apps/app").exists());
    let mut args = base.to_vec();
    args.extend(["--ca-cert", s(&pem)]);
    let r = json(&run(&args));
    assert_eq!(r["ok"], true, "{}", r);
    assert!(root.join("apps/app/payload/data.bin").exists());

    let plain = run(&[
        "install-remote",
        "app",
        "--repo",
        "http://repo.example",
        "--root",
        s(&root),
        "--json",
    ]);
    assert!(json(&plain)["error"]
        .as_str()
        .unwrap()
        .contains("unencrypted"));
}

/// Packs an archive with a hostile entry and signs it with the trusted key.
fn hostile_package(t: &TempDir, name: &str, build: impl Fn(&mut tar::Builder<Vec<u8>>)) -> PathBuf {
    let mut b = tar::Builder::new(Vec::new());
    let manifest = br#"{"id":"evil","name":"Evil","version":"1.0"}"#;
    let mut h = tar::Header::new_gnu();
    h.set_size(manifest.len() as u64);
    h.set_mode(0o644);
    h.set_cksum();
    b.append_data(&mut h, "manifest.json", &manifest[..])
        .unwrap();
    build(&mut b);
    let path = t.join(name);
    let mut gz = flate2::write::GzEncoder::new(
        fs::File::create(&path).unwrap(),
        flate2::Compression::fast(),
    );
    gz.write_all(&b.into_inner().unwrap()).unwrap();
    gz.finish().unwrap();

    use ed25519_dalek::Signer;
    use sha2::Digest;
    let hex = |b: &[u8]| b.iter().map(|x| format!("{:02x}", x)).collect::<String>();
    let seed = fs::read_to_string(t.join("keys/signing.key")).unwrap();
    let seed: Vec<u8> = (0..32)
        .map(|i| u8::from_str_radix(&seed[i * 2..i * 2 + 2], 16).unwrap())
        .collect();
    let key = ed25519_dalek::SigningKey::from_bytes(&seed.try_into().unwrap());
    let sha = hex(&sha2::Sha256::digest(fs::read(&path).unwrap()));
    let sig = serde_json::json!({
        "package_id": "evil", "version": "1.0", "sha256": sha,
        "ed25519_sig_hex": hex(&key.sign(sha.as_bytes()).to_bytes())
    });
    fs::write(format!("{}.sig", path.display()), sig.to_string()).unwrap();
    path
}

#[test]
fn hostile_archives_cannot_leave_the_install_directory() {
    let (t, root, _) = setup("hostile");
    let header = |kind: tar::EntryType, path: &str, size: u64| {
        let mut h = tar::Header::new_gnu();
        h.set_entry_type(kind);
        // Written directly: the builder would refuse the unsafe path itself.
        h.as_old_mut().name[..path.len()].copy_from_slice(path.as_bytes());
        h.set_size(size);
        h.set_mode(0o644);
        h
    };
    let dotdot = hostile_package(&t, "dotdot.hpkg", |b| {
        let mut h = header(tar::EntryType::Regular, "payload/../../../../escaped", 1);
        h.set_cksum();
        b.append(&h, &b"x"[..]).unwrap();
    });
    let link = hostile_package(&t, "link.hpkg", |b| {
        let mut h = header(tar::EntryType::Symlink, "payload/out", 0);
        h.set_link_name("/etc").unwrap();
        h.set_cksum();
        b.append(&h, &b""[..]).unwrap();
    });
    let device = hostile_package(&t, "dev.hpkg", |b| {
        let mut h = header(tar::EntryType::Char, "payload/mem", 0);
        h.set_cksum();
        b.append(&h, &b""[..]).unwrap();
    });
    for p in [dotdot, link, device] {
        let out = run(&[
            "install",
            s(&p),
            "--root",
            s(&root),
            "--pubkey",
            s(&t.join("keys/trusted.pub")),
        ]);
        assert!(!out.status.success(), "{}", p.display());
        let err = String::from_utf8_lossy(&out.stderr).to_string();
        assert!(
            err.contains("Unsafe path") || err.contains("Unsupported entry"),
            "{}",
            err
        );
    }
    assert!(!root.join("apps/evil").exists());
    assert!(!t.join("escaped").exists());
    let left = fs::read_dir(root.join("apps")).unwrap().count();
    assert_eq!(left, 0);
}

#[test]
fn schedule_writes_valid_enabled_units() {
    let t = TempDir::new("schedule");
    let root = t.join("root");
    ok(&[
        "schedule-install",
        "--calendar",
        "Mon..Fri 03:30",
        "--root",
        s(&root),
    ]);
    let dir = root.join("etc/systemd/system");
    let link = dir.join("timers.target.wants/halalpkg-update.timer");
    assert_eq!(
        fs::read_link(&link).unwrap(),
        Path::new("/etc/systemd/system/halalpkg-update.timer")
    );
    match Command::new("systemd-analyze")
        .args(["verify", "--man=no"])
        .arg(dir.join("halalpkg-update.timer"))
        .arg(dir.join("halalpkg-update.service"))
        .output()
    {
        Ok(o) => {
            let err = String::from_utf8_lossy(&o.stderr);
            assert!(!err.contains("halalpkg-update"), "{}", err);
        }
        Err(_) => eprintln!("SKIPPED: systemd-analyze is not installed"),
    }
    assert!(
        !run(&["schedule-install", "--calendar", "x\ny", "--root", s(&root)])
            .status
            .success()
    );
    ok(&["schedule-remove", "--root", s(&root)]);
    assert!(!link.exists() && !dir.join("halalpkg-update.service").exists());
}

fn sha256(path: &Path) -> String {
    use sha2::Digest;
    sha2::Sha256::digest(fs::read(path).unwrap())
        .iter()
        .map(|b| format!("{:02x}", b))
        .collect()
}

#[test]
fn deb_is_installed_by_the_real_dpkg() {
    if unsafe { libc::geteuid() } != 0
        || Command::new("dpkg-deb").arg("--version").output().is_err()
    {
        eprintln!("SKIPPED: needs root and dpkg");
        return;
    }
    let t = TempDir::new("deb");
    let tree = t.join("tree");
    fs::create_dir_all(tree.join("DEBIAN")).unwrap();
    fs::create_dir_all(tree.join("usr/share/halal-demo")).unwrap();
    fs::write(tree.join("usr/share/halal-demo/hello"), "salaam").unwrap();
    fs::write(
        tree.join("DEBIAN/control"),
        "Package: halal-demo\nVersion: 1.4-2\nArchitecture: all\nMaintainer: T <t@example.org>\nDescription: demo\n",
    )
    .unwrap();
    let deb = t.join("demo.deb");
    let built = Command::new("dpkg-deb")
        .arg("--build")
        .arg(&tree)
        .arg(&deb)
        .output()
        .unwrap();
    assert!(built.status.success());
    let root = t.join("root");
    let wrong = run(&[
        "install-external",
        s(&deb),
        "--sha256",
        &"0".repeat(64),
        "--root",
        s(&root),
        "--json",
    ]);
    assert!(json(&wrong)["error"]
        .as_str()
        .unwrap()
        .contains("SHA-256 mismatch"));
    let missing = run(&["install-external", s(&deb), "--root", s(&root)]);
    assert!(!missing.status.success());

    let r = json(&run(&[
        "install-external",
        s(&deb),
        "--sha256",
        &sha256(&deb),
        "--root",
        s(&root),
        "--json",
    ]));
    assert_eq!(r["ok"], true, "{}", r);
    assert_eq!(r["version"], "1.4-2");
    let file = root.join("usr/share/halal-demo/hello");
    assert_eq!(fs::read_to_string(&file).unwrap(), "salaam");
    ok(&["remove-external", "halal-demo", "--root", s(&root)]);
    assert!(!file.exists());
}

#[test]
fn appimage_becomes_a_desktop_application() {
    let t = TempDir::new("appimage");
    let root = t.join("root");
    // A real program with the AppImage mark in the ELF padding, so that the
    // installed file can be started.
    let mut elf = fs::read("/bin/true").unwrap();
    elf[8..11].copy_from_slice(b"AI\x02");
    let file = t.join("Quran.AppImage");
    fs::write(&file, &elf).unwrap();
    let sha = sha256(&file);
    let r = json(&run(&[
        "install-external",
        s(&file),
        "--sha256",
        &sha,
        "--root",
        s(&root),
        "--json",
    ]));
    assert_eq!(r["ok"], true, "{}", r);
    let installed = root.join("opt/halal-appimages/Quran.AppImage");
    assert!(Command::new(&installed).status().unwrap().success());
    let entry = root.join("usr/share/applications/halal-appimage-Quran.desktop");
    let text = fs::read_to_string(&entry).unwrap();
    assert!(text.contains("Exec=/opt/halal-appimages/Quran.AppImage"));
    let evil = run(&[
        "install-external",
        s(&file),
        "--sha256",
        &sha,
        "--root",
        s(&root),
        "--name",
        "../../x",
    ]);
    assert!(!evil.status.success());

    // A link planted at the target is replaced, not followed.
    let victim = t.join("victim");
    fs::write(&victim, "keep").unwrap();
    fs::remove_file(&installed).unwrap();
    symlink(&victim, &installed).unwrap();
    ok(&[
        "install-external",
        s(&file),
        "--sha256",
        &sha,
        "--root",
        s(&root),
    ]);
    assert_eq!(fs::read_to_string(&victim).unwrap(), "keep");
    ok(&["remove-external", "Quran", "--root", s(&root)]);
    assert!(!installed.exists() && !entry.exists());
}

#[test]
fn flatpakref_is_handed_to_flatpak_only_when_verifiable() {
    let t = TempDir::new("flatpak");
    let (root, bin, log) = (t.join("root"), t.join("bin"), t.join("log"));
    fs::create_dir_all(&bin).unwrap();
    let fake = format!(
        "#!/bin/sh\necho \"$FLATPAK_SYSTEM_DIR|$*\" >> '{}'\n[ \"$1\" = info ] && echo '     Version: 3.1'\nexit 0\n",
        log.display()
    );
    let text = t.join("fake-flatpak");
    fs::write(&text, fake).unwrap();
    fs::set_permissions(&text, fs::Permissions::from_mode(0o755)).unwrap();
    // A program cannot start while any process has it open for writing, and
    // other tests here fork at any time. So another process writes it.
    let copied = Command::new("cp")
        .args([&text, &bin.join("flatpak")])
        .status();
    assert!(copied.unwrap().success());
    let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap());
    let install = |text: &str| {
        let f = t.join("a.flatpakref");
        fs::write(&f, text).unwrap();
        command(&[
            "install-external",
            s(&f),
            "--sha256",
            &sha256(&f),
            "--root",
            s(&root),
            "--json",
        ])
        .env("PATH", &path)
        .output()
        .unwrap()
    };
    let good = "[Flatpak Ref]\nName=org.halalos.Quran\nUrl=https://repo.example/r\nGPGKey=AAAA\n";
    let r = json(&install(good));
    assert_eq!(r["ok"], true, "{}", r);
    assert_eq!(r["version"], "3.1");
    let calls = fs::read_to_string(&log).unwrap();
    assert!(calls.contains("install --system --noninteractive --assumeyes --from"));
    assert!(calls.contains("root/var/lib/flatpak|"));
    let before = calls.lines().count();
    let unsafe_refs: BTreeSet<String> = [
        good.replace("https://", "http://"),
        good.replace("GPGKey=AAAA\n", ""),
        good.replace("org.halalos.Quran", "--user"),
    ]
    .into();
    for text in unsafe_refs {
        assert!(!install(&text).status.success(), "{}", text);
    }
    assert_eq!(fs::read_to_string(&log).unwrap().lines().count(), before);
}
