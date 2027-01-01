//! Live protection, shown against real files, mounts and processes.

mod common;
use common::*;
use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::os::unix::fs::PermissionsExt;
use std::process::Command;

#[test]
fn new_malware_is_quarantined_the_moment_it_is_written() {
    let d = Dir::new("realtime");
    fs::create_dir(d.0.join("home")).unwrap();
    let (home, q, out) = (d.path("home"), d.path("q"), d.path("out"));
    let list = d.write(
        "list.csv",
        // SHA-256 of "known bad".
        format!("# digests\n{}\n", sha256("known bad")),
    );
    let _p = start(
        &[
            "--realtime",
            &home,
            "--quarantine-dir",
            &q,
            "--malware-list",
            &list,
        ],
        &out,
    );
    wait_for("start", || contains(&out, "watching"));

    d.write("home/eicar.com", EICAR.concat());
    wait_for("quarantine", || !d.0.join("home/eicar.com").exists());
    // In a folder that is newer than the watch, and by digest.
    fs::create_dir_all(d.0.join("home/a/b")).unwrap();
    d.write("home/a/b/tool", "known bad");
    wait_for("digest", || !d.0.join("home/a/b/tool").exists());
    // Moved in under another name, as browsers do after a download.
    d.write("part", EICAR.concat());
    fs::rename(d.0.join("part"), d.0.join("home/done")).unwrap();
    wait_for("moved file", || !d.0.join("home/done").exists());
    // A heuristic match is reported, but the user's file stays.
    d.write("home/note.txt", "I read about telemetry.org today");
    wait_for("heuristic", || {
        contains(&out, "HalalGuard_Telemetry_Collector")
    });
    assert!(d.0.join("home/note.txt").exists());

    let list = json(&ok(&["--quarantine-list", "--quarantine-dir", &q]));
    assert_eq!(list.as_array().unwrap().len(), 3);
    let mode = fs::metadata(&q).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o700);
}

fn sha256(s: &str) -> String {
    use std::process::Stdio;
    let mut c = Command::new("sha256sum")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    c.stdin.take().unwrap().write_all(s.as_bytes()).unwrap();
    text(&c.wait_with_output().unwrap())[..64].to_string()
}

#[test]
fn newly_mounted_media_are_scanned() {
    let d = Dir::new("mounts");
    fs::create_dir(d.0.join("stick")).unwrap();
    fs::create_dir(d.0.join("mnt")).unwrap();
    d.write("stick/autorun.exe", EICAR.concat());
    d.write("stick/photo.jpg", "fine");
    let out = d.path("out");
    let script = format!(
        "{bin} --watch-mounts --all-mounts --quarantine-dir {d}/q --seconds 20 >{out} 2>&1 & P=$!; \
         trap 'kill $P 2>/dev/null' EXIT; \
         for i in $(seq 200); do grep -q watching {out} && break; sleep 0.05; done; \
         mount --bind {d}/stick {d}/mnt || exit 99; \
         for i in $(seq 200); do grep -q 'finding(s)' {out} && break; sleep 0.05; done; cat {out}",
        bin = BIN,
        d = d.0.display(),
        out = out
    );
    let flags = if is_root() { "-m" } else { "-rm" };
    let o = Command::new("unshare")
        .args([flags, "bash", "-c", &script])
        .output()
        .unwrap();
    if !o.status.success() {
        return skip("newly_mounted_media_are_scanned", &errors(&o));
    }
    let t = text(&o);
    assert!(t.contains("2 file(s) scanned, 1 finding(s)"), "{}", t);
    assert!(t.contains("\"source\":\"removable\""), "{}", t);
    assert!(!d.0.join("stick/autorun.exe").exists());
    assert!(d.0.join("stick/photo.jpg").exists());
}

#[test]
fn mass_encryption_is_stopped_and_normal_work_is_not() {
    let name = "mass_encryption_is_stopped_and_normal_work_is_not";
    if !is_root() {
        return skip(name, "fanotify needs root");
    }
    let d = Dir::new("ransom");
    fs::create_dir(d.0.join("docs")).unwrap();
    let (docs, out) = (d.path("docs"), d.path("out"));
    for i in 0..60 {
        d.write(
            &format!("docs/{}.txt", i),
            "my important text\n".repeat(200),
        );
    }
    let _guard = start(&["--ransomware-guard", &docs, "--action", "stop"], &out);
    wait_for("start", || {
        contains(&out, "active") || contains(&out, "Error")
    });
    if contains(&out, "Error") {
        return skip(name, &fs::read_to_string(&out).unwrap());
    }

    // Ordinary mass work: many text files, by one process.
    let sh = |script: String| Command::new("bash").args(["-c", &script]).spawn().unwrap();
    let mut normal = Running(sh(format!(
        "for i in $(seq 60); do echo note $i > {}/n$i; done",
        docs
    )));
    assert!(normal.0.wait().unwrap().success());
    // What a browser does: many random-looking files in a hidden folder.
    let mut browser = Running(sh(format!(
        "mkdir {0}/.cache; for i in $(seq 60); do head -c 4000 /dev/urandom > {0}/.cache/$i; done",
        docs
    )));
    assert!(browser.0.wait().unwrap().success());
    std::thread::sleep(std::time::Duration::from_millis(500));
    assert!(!contains(&out, "mass-encryption"));

    // Replaces each file with random data, with a helper process per file.
    let bad = Running(sh(format!(
        "for f in {}/*.txt; do head -c 4000 /dev/urandom > $f; sleep 0.01; done; echo finished",
        docs
    )));
    wait_for("alert", || contains(&out, "mass-encryption"));
    let line = fs::read_to_string(&out).unwrap();
    let line = line
        .lines()
        .find(|l| l.contains("mass-encryption"))
        .unwrap();
    let alert = json(line);
    assert_eq!(alert["pid"], bad.0.id(), "{}", alert);
    assert_eq!(alert["action"], "stopped");
    let state = fs::read_to_string(format!("/proc/{}/stat", bad.0.id())).unwrap();
    assert!(state.contains(") T "), "{}", state);
    let untouched = (0..60)
        .filter(|i| contains(&d.path(&format!("docs/{}.txt", i)), "my important text"))
        .count();
    assert!(untouched >= 20, "only {} files were saved", untouched);
}

#[test]
fn programs_that_hide_in_temporary_directories_are_reported() {
    let d = Dir::new("behaviour");
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let hidden = d.path("hidden");
    // Not `fs::copy`: a program cannot start while any process has it open for
    // writing, and other tests here fork at any time.
    let copied = Command::new("cp").args(["/bin/bash", &hidden]).status();
    assert!(copied.unwrap().success());
    let bad = Running(
        Command::new(&hidden)
            .args([
                "-c",
                &format!("exec 3<>/dev/tcp/127.0.0.1/{}; read -u 3 x", port),
            ])
            .spawn()
            .unwrap(),
    );
    let _conn = listener.accept().unwrap();
    fs::remove_file(&hidden).unwrap();
    let o = run(&["--processes"]);
    assert_eq!(o.status.code(), Some(2));
    let found = json(&text(&o));
    let kinds: Vec<&str> = found
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["process"]["pid"] == bad.0.id())
        .map(|f| f["kind"].as_str().unwrap())
        .collect();
    assert!(kinds.contains(&"deleted-temporary-program"), "{:?}", kinds);
    assert!(
        kinds.contains(&"temporary-program-with-network"),
        "{:?}",
        kinds
    );
}

#[test]
fn traffic_is_counted_for_each_process() {
    if !installed("ss") {
        return skip("traffic_is_counted_for_each_process", "ss is not installed");
    }
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let mut client = TcpStream::connect(("127.0.0.1", port)).unwrap();
    let (mut server, _) = listener.accept().unwrap();
    let monitor = std::thread::spawn(|| ok(&["--traffic", "--seconds", "2"]));
    std::thread::sleep(std::time::Duration::from_millis(700));
    client.write_all(&vec![1u8; 300_000]).unwrap();
    server.read_exact(&mut vec![0u8; 300_000]).unwrap();
    let report = json(&monitor.join().unwrap());
    let me = report["tcp_by_process"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["process"]["pid"] == std::process::id())
        .unwrap_or_else(|| panic!("{}", report));
    let sent = me["sent_bytes"].as_u64().unwrap();
    assert!((300_000..400_000).contains(&sent), "{}", me);
    let peer = format!("127.0.0.1:{}", port);
    assert!(me["peers"].as_array().unwrap().iter().any(|p| *p == peer));
}

#[test]
fn scheduled_scan_and_protection_units_are_valid_and_enabled() {
    let d = Dir::new("units");
    let root = d.path("root");
    fs::create_dir(&root).unwrap();
    let scan = ["--schedule-install", "/home", "--cron", "*-*-* 03:10:00"];
    ok(&[&scan[..], &["--target-root", &root, "--binary", BIN]].concat());
    ok(&[
        "--protection-install",
        "/home",
        "/srv",
        "--target-root",
        &root,
        "--binary",
        BIN,
    ]);
    let units = d.0.join("root/etc/systemd/system");
    for link in [
        "timers.target.wants/halalguard-scan.timer",
        "multi-user.target.wants/halalguard-realtime.service",
        "multi-user.target.wants/halalguard-ransomware.service",
    ] {
        assert!(units.join(link).is_symlink(), "{}", link);
    }
    let bad = run(&[
        "--schedule-install",
        "/home",
        "--cron",
        "daily\nX=1",
        "--target-root",
        &root,
    ]);
    assert!(!bad.status.success());

    // The command in the unit really scans: point one at an infected folder.
    fs::create_dir(d.0.join("data")).unwrap();
    d.write("data/x", EICAR.concat());
    let data = d.path("data");
    ok(&[
        "--schedule-install",
        &data,
        "--target-root",
        &root,
        "--binary",
        BIN,
    ]);
    let service = fs::read_to_string(units.join("halalguard-scan.service")).unwrap();
    let command = service
        .lines()
        .find_map(|l| l.strip_prefix("ExecStart="))
        .unwrap();
    let words: Vec<&str> = command.split(' ').collect();
    let o = Command::new(words[0]).args(&words[1..]).output().unwrap();
    assert_eq!(o.status.code(), Some(2));
    assert!(text(&o).contains("EICAR_Test_File"));

    if installed("systemd-analyze") {
        for u in [
            "halalguard-scan.timer",
            "halalguard-realtime.service",
            "halalguard-ransomware.service",
        ] {
            let o = Command::new("systemd-analyze")
                .args(["verify", "--man=no"])
                .arg(units.join(u))
                .output()
                .unwrap();
            let problems = errors(&o);
            assert!(!problems.contains("halalguard"), "{}", problems);
        }
    } else {
        skip("unit check", "systemd-analyze is not installed");
    }
    ok(&["--protection-remove", "--target-root", &root]);
    assert!(!units.join("halalguard-scan.timer").exists());
}
