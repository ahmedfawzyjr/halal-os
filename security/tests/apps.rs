//! Permissions and firewall rules, shown from inside apps.

mod common;
use common::*;
use serde_json::{json, Value};
use std::fs;
use std::net::TcpListener;
use std::process::{Command, Output};
use std::time::Instant;

/// A manifest that asks for the network.
fn online(capabilities: &[&str]) -> Value {
    json!({
        "capabilities": capabilities,
        "resource_limits": {
            "max_memory_mb": 256, "max_cpu_pct": 50, "max_open_files": 64, "network_mode": "host"
        }
    })
}

struct App {
    dir: Dir,
}

impl App {
    fn new(name: &str) -> Option<Self> {
        let app = Self {
            dir: Dir::new(name),
        };
        let o = app.launch("true", json!({}));
        if !o.status.success() && errors(&o).contains("namespace") {
            skip(name, &errors(&o));
            return None;
        }
        assert!(o.status.success(), "{}", errors(&o));
        Some(app)
    }

    fn command(&self, script: &str, changes: Value) -> Command {
        let mut m = json!({
            "app_id": "org.halalos.test", "version": "1.0", "entrypoint": "bash",
            "args": ["-c", script]
        });
        for (k, v) in changes.as_object().unwrap() {
            m[k] = v.clone();
        }
        let manifest = self.dir.write("manifest.json", m.to_string());
        let mut c = Command::new(BIN);
        c.args(["--launch", &manifest])
            .args(self.files())
            .env("HALAL_APP_DATA_DIR", self.dir.path("data"));
        c
    }

    fn files(&self) -> Vec<String> {
        [
            ("--perm-db", "perms.json"),
            ("--firewall-db", "fw.json"),
            ("--launch-log", "log.jsonl"),
        ]
        .iter()
        .flat_map(|(f, n)| [f.to_string(), self.dir.path(n)])
        .collect()
    }

    fn launch(&self, script: &str, changes: Value) -> Output {
        self.command(script, changes).output().unwrap()
    }

    fn sec(&self, args: &[&str]) -> Output {
        Command::new(BIN)
            .args(args)
            .args(self.files())
            .output()
            .unwrap()
    }

    fn grant(&self, args: &[&str]) {
        let o = self.sec(&[&["--perm-grant", "org.halalos.test"], args].concat());
        assert!(o.status.success(), "{}", errors(&o));
    }
}

#[test]
fn manifest_wishes_count_only_when_the_user_granted_them() {
    let Some(a) = App::new("grants") else { return };
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let script = format!("(exec 3<>/dev/tcp/127.0.0.1/{}) && echo ONLINE", port);
    let wants = online(&["network", "local_storage"]);

    let o = a.launch(&script, wants.clone());
    assert!(!text(&o).contains("ONLINE"));
    assert!(errors(&o).contains("'network' is not granted"));
    a.grant(&["network"]);
    assert_eq!(text(&a.launch(&script, wants.clone())), "ONLINE");
    // Granted by the user, but the app never asked for it.
    assert!(!text(&a.launch(&script, json!({}))).contains("ONLINE"));
    // A firewall rule without any network wins over the permission.
    let set = a.sec(&["--app-firewall-set", "org.halalos.test", "deny"]);
    assert!(set.status.success());
    assert!(!text(&a.launch(&script, wants.clone())).contains("ONLINE"));
    a.sec(&["--app-firewall-remove", "org.halalos.test"]);

    let review = json_of(&a.sec(&["--perm-review"]));
    assert_eq!(review[0]["permission"], "network");
    assert!(review[0]["last_used_unix"].is_u64());
    let log = json_of(&a.sec(&["--perm-log"]));
    assert!(log
        .as_array()
        .unwrap()
        .iter()
        .any(|e| e["denied"][0] == "network"));
    let privacy = json_of(&a.sec(&["--privacy"]));
    assert!(privacy["camera_open_in"].is_array());

    // A damaged database grants nothing and is not overwritten.
    a.dir.write("perms.json", "{ damaged");
    assert!(!a.launch("true", wants).status.success());
    let o = a.sec(&["--perm-grant", "org.halalos.test", "camera"]);
    assert!(!o.status.success());
    assert!(contains(&a.dir.path("perms.json"), "damaged"));
}

fn json_of(o: &Output) -> Value {
    assert!(o.status.success(), "{}", errors(o));
    common::json(&text(o))
}

#[test]
fn a_permission_that_ends_ends_the_app() {
    let Some(a) = App::new("ending") else { return };
    let wants = online(&["network"]);
    a.grant(&["network", "--ttl", "2"]);
    let start = Instant::now();
    let o = a.launch("sleep 30", wants.clone());
    assert_eq!(o.status.code(), Some(126), "{}", errors(&o));
    assert!(start.elapsed().as_secs() < 10);

    a.grant(&["network"]);
    let mut child = Running(a.command("sleep 30", wants).spawn().unwrap());
    wait_for("second launch", || {
        fs::read_to_string(a.dir.path("log.jsonl"))
            .is_ok_and(|t| t.matches("\"launch\"").count() == 3)
    });
    a.sec(&["--perm-revoke", "org.halalos.test", "network"]);
    assert_eq!(child.0.wait().unwrap().code(), Some(126));
}

#[test]
fn an_app_cannot_write_its_own_permissions() {
    let Some(a) = App::new("control") else { return };
    let o = a.launch("true", json!({"writable_paths": [a.dir.0]}));
    assert!(
        errors(&o).contains("change its own permissions"),
        "{}",
        errors(&o)
    );
}

#[test]
fn firewall_rules_apply_to_one_app_only() {
    let name = "firewall_rules_apply_to_one_app_only";
    let Some(a) = App::new("firewall") else {
        return;
    };
    a.grant(&["network"]);
    let try_all = "for t in 127.0.0.2/81 127.0.0.2/82 127.0.0.3/81; do \
        (exec 3<>/dev/tcp/$t) 2>/dev/null && echo yes || echo no; done | xargs";
    // The manifest file is written; the command runs inside the namespace.
    drop(a.command(try_all, online(&["network"])));
    let files = a.files().join(" ");
    let script = format!(
        "serve 127.0.0.2 81; serve 127.0.0.2 82; serve 127.0.0.3 81; sleep 0.5; \
         app() {{ HALAL_APP_DATA_DIR={dir}/data $SEC --launch {dir}/manifest.json {files}; }}; \
         fw() {{ $SEC --app-firewall-set org.halalos.test \"$@\" {files} >/dev/null; }}; \
         echo none: $(app); \
         fw allow-listed --dest 127.0.0.2:81; echo allow: $(app); \
         echo others: $({try_all}); \
         fw block-listed --dest 127.0.0.2/32; echo block: $(app); \
         fw deny --uid 65534; $SEC --app-firewall-apply {files} >/dev/null; \
         echo uid: $(setpriv --reuid 65534 --regid 65534 --clear-groups bash -c '{try_all}'); \
         echo root: $({try_all}); rmdir /sys/fs/cgroup/halal-apps/org.halalos.test 2>/dev/null || true",
        dir = a.dir.0.display(),
        files = files,
        try_all = try_all,
    );
    let Some(o) = isolated(name, &script) else {
        return;
    };
    let t = text(&o);
    let line = |k: &str| {
        t.lines()
            .find_map(|l| l.strip_prefix(k))
            .unwrap_or_else(|| panic!("{}\n{}", t, errors(&o)))
            .trim()
            .to_string()
    };
    assert_eq!(line("none:"), "yes yes yes", "{}", errors(&o));
    assert_eq!(line("allow:"), "yes no no", "{}", errors(&o));
    assert_eq!(line("others:"), "yes yes yes");
    assert_eq!(line("block:"), "no no yes");
    assert_eq!(line("uid:"), "no no no");
    assert_eq!(line("root:"), "yes yes yes");
}

#[test]
fn countries_are_blocked_with_a_real_address_list() {
    let d = Dir::new("geo");
    // Loopback addresses stand in for a country, so that a connection can be
    // tried without the internet.
    let db = d.write(
        "geo.csv",
        "127.0.0.2,127.0.0.2,XX\n127.0.0.3,127.0.0.3,YY\n",
    );
    let unknown = run(&["--geo-block", "QQ", "--geo-db", &db]);
    assert!(!unknown.status.success());
    let script = format!(
        "serve 127.0.0.2 81; serve 127.0.0.3 81; sleep 0.5; \
         $SEC --geo-block xx --geo-db {} --apply; $SEC --geo-block xx --geo-db {} --apply; \
         for t in 127.0.0.2 127.0.0.3; do (exec 3<>/dev/tcp/$t/81) 2>/dev/null && echo $t yes || echo $t no; done; \
         $SEC --geo-unblock; (exec 3<>/dev/tcp/127.0.0.2/81) && echo unblocked; \
         if [ -e /usr/share/tor/geoip ]; then $SEC --geo-block CN,RU --apply; \
         nft get element inet halal_geoblock blocked4 '{{ 1.0.1.5 }}' >/dev/null && echo debian list; fi",
        db, db
    );
    let Some(o) = isolated("countries_are_blocked_with_a_real_address_list", &script) else {
        return;
    };
    let t = text(&o);
    for want in ["127.0.0.2 no", "127.0.0.3 yes", "unblocked"] {
        assert!(t.contains(want), "{}\n{}", t, errors(&o));
    }
    if std::path::Path::new("/usr/share/tor/geoip").exists() {
        assert!(t.contains("debian list"), "{}\n{}", t, errors(&o));
    }
}

#[test]
fn vpn_kill_switch_lets_only_the_tunnel_out() {
    let name = "vpn_kill_switch_lets_only_the_tunnel_out";
    let d = Dir::new("vpn");
    let key = "xTIBA5rboUvnH4htodjb6e697QjLERt1NAB4mZqp8Dg=";
    let config = ok(&["--wireguard-config", "192.0.2.1:51820", key]);
    let hook = |k: &str| {
        let line = config.lines().find_map(|l| l.strip_prefix(k)).unwrap();
        line.replace("%i", "tun9")
    };
    let (up, down) = (
        d.write("up", hook("PostUp = ")),
        d.write("down", hook("PostDown = ")),
    );
    // Stands in for `wg show tun9 fwmark`.
    d.write("wg", "#!/bin/sh\necho 0xca6c\n");
    let script = format!(
        "chmod +x {dir}/wg; \
         ip link add eth9 type veth peer name p1; ip link set p1 up; ip addr add 10.9.0.1/24 dev eth9; ip link set eth9 up; \
         ip link add tun9 type veth peer name p2; ip link set p2 up; ip addr add 10.8.0.1/24 dev tun9; ip link set tun9 up; \
         send() {{ python3 -c 'import socket,sys\n\
s=socket.socket(socket.AF_INET,socket.SOCK_DGRAM)\n\
s.setsockopt(socket.SOL_SOCKET,36,int(sys.argv[2],0))\n\
try: s.sendto(b\"x\",(sys.argv[1],9)); print(\"out\")\n\
except PermissionError: print(\"blocked\")' $1 $2; }}; \
         PATH={dir}:$PATH bash {up}; PATH={dir}:$PATH bash {up}; \
         echo plain $(send 10.9.0.2 0); echo tunnel $(send 10.8.0.2 0); \
         echo wireguard $(send 10.9.0.2 0xca6c); bash {down}; echo after $(send 10.9.0.2 0)",
        dir = d.0.display(),
        up = up,
        down = down
    );
    let Some(o) = isolated(name, &script) else {
        return;
    };
    let t = text(&o);
    for want in ["plain blocked", "tunnel out", "wireguard out", "after out"] {
        assert!(t.contains(want), "{}\n{}", t, errors(&o));
    }
}

#[test]
fn flatpak_gets_the_granted_permissions_and_loses_the_others() {
    let d = Dir::new("flatpak");
    let db = d.path("p.json");
    let app = "org.example.App";
    ok(&["--perm-grant", app, "network", "--perm-db", &db]);
    let options = ok(&["--flatpak-apply", app, "--perm-db", &db, "--dry-run"]);
    assert!(options.contains("--share=network") && options.contains("--nodevice=all"));
    assert!(!run(&["--flatpak-apply", "--reset", "--perm-db", &db])
        .status
        .success());
    if !installed("flatpak") {
        return skip("flatpak override", "flatpak is not installed");
    }
    let sec = |args: &[&str]| {
        let o = Command::new(BIN)
            .args(args)
            .env("HOME", &d.0)
            .env_remove("XDG_DATA_HOME")
            .output();
        let o = o.unwrap();
        assert!(o.status.success(), "{}", errors(&o));
    };
    let show = || {
        let o = Command::new("flatpak")
            .args(["override", "--user", "--show", app])
            .env("HOME", &d.0)
            .env_remove("XDG_DATA_HOME")
            .output();
        text(&o.unwrap())
    };
    sec(&["--flatpak-apply", app, "--perm-db", &db]);
    let first = show();
    assert!(first.contains("shared=network;"), "{}", first);
    assert!(
        first.contains("!pulseaudio") && first.contains("!all"),
        "{}",
        first
    );
    ok(&["--perm-revoke", app, "network", "--perm-db", &db]);
    sec(&["--flatpak-apply", app, "--perm-db", &db]);
    assert!(show().contains("shared=!network;"), "{}", show());
}
