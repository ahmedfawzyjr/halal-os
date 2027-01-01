//! Runs the login screen on a real terminal (a pty) against a stand-in for
//! greetd that speaks its protocol.

use serde_json::{json, Value};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::os::fd::{FromRawFd, OwnedFd};
use std::os::unix::net::UnixListener;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const BIN: &str = env!("CARGO_BIN_EXE_halaldm");

/// Answers like greetd with a PAM stack that asks for a password and a code.
fn serve(listener: UnixListener, log: Arc<Mutex<Vec<Value>>>) {
    for stream in listener.incoming() {
        let mut stream = stream.unwrap();
        let mut step = 0;
        loop {
            let mut length = [0; 4];
            if stream.read_exact(&mut length).is_err() {
                break;
            }
            let mut data = vec![0; u32::from_ne_bytes(length) as usize];
            stream.read_exact(&mut data).unwrap();
            let request: Value = serde_json::from_slice(&data).unwrap();
            log.lock().unwrap().push(request.clone());
            let ask = |kind: &str, text: &str| json!({"type": "auth_message", "auth_message_type": kind, "auth_message": text});
            let failed = json!({"type": "error", "error_type": "auth_error", "description": "x"});
            let reply = match request["type"].as_str().unwrap() {
                "create_session" => ask("secret", "Password:"),
                "post_auth_message_response" => {
                    step += 1;
                    match (step, &request["response"]) {
                        (1, r) if r == "correct horse" => ask("info", "Touch\u{1b}[2J your key."),
                        (2, Value::Null) => ask("visible", "Code:"),
                        (3, r) if r == "123456" => json!({"type": "success"}),
                        _ => failed,
                    }
                }
                _ => json!({"type": "success"}),
            };
            let data = reply.to_string();
            stream
                .write_all(&(data.len() as u32).to_ne_bytes())
                .unwrap();
            stream.write_all(data.as_bytes()).unwrap();
        }
    }
}

struct Terminal {
    child: Child,
    keyboard: File,
    screen: Arc<Mutex<Vec<u8>>>,
    seen: usize,
}

impl Terminal {
    fn start(mut command: Command) -> Self {
        let (mut master, mut slave) = (0, 0);
        let null = std::ptr::null_mut();
        let r = unsafe { libc::openpty(&mut master, &mut slave, null, null.cast(), null.cast()) };
        assert_eq!(r, 0);
        let slave = unsafe { OwnedFd::from_raw_fd(slave) };
        let keyboard = unsafe { File::from_raw_fd(master) };
        let child = command
            .stdin(Stdio::from(slave.try_clone().unwrap()))
            .stdout(Stdio::from(slave.try_clone().unwrap()))
            .stderr(Stdio::from(slave))
            .spawn()
            .unwrap();
        // The command still holds our copies of the terminal.
        drop(command);
        let screen = Arc::new(Mutex::new(Vec::new()));
        let (mut from, to) = (keyboard.try_clone().unwrap(), screen.clone());
        std::thread::spawn(move || {
            let mut buf = [0; 4096];
            while let Ok(n @ 1..) = from.read(&mut buf) {
                to.lock().unwrap().extend_from_slice(&buf[..n]);
            }
        });
        Self {
            child,
            keyboard,
            screen,
            seen: 0,
        }
    }

    fn text(&self) -> String {
        String::from_utf8_lossy(&self.screen.lock().unwrap()).into_owned()
    }

    /// Waits for new text, then types a line.
    fn answer(&mut self, question: &str, line: &str) {
        let end = Instant::now() + Duration::from_secs(10);
        loop {
            let text = self.text();
            if let Some(at) = text[self.seen..].find(question) {
                self.seen += at + question.len();
                break;
            }
            assert!(Instant::now() < end, "no '{}' in: {}", question, text);
            std::thread::sleep(Duration::from_millis(10));
        }
        self.keyboard.write_all(line.as_bytes()).unwrap();
        self.keyboard.write_all(b"\n").unwrap();
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

struct Setup {
    dir: PathBuf,
    log: Arc<Mutex<Vec<Value>>>,
}

impl Setup {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("halaldm-{}-{}", name, std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("wayland-sessions")).unwrap();
        for (id, name) in [("kde", "Halal Desktop"), ("sway", "Sway")] {
            fs::write(
                dir.join(format!("wayland-sessions/{}.desktop", id)),
                format!(
                    "[Desktop Entry]\nName={}\nExec=/usr/bin/{} --start\nDesktopNames=X;\n",
                    name, id
                ),
            )
            .unwrap();
        }
        let log = Arc::new(Mutex::new(Vec::new()));
        let listener = UnixListener::bind(dir.join("sock")).unwrap();
        let shared = log.clone();
        std::thread::spawn(move || serve(listener, shared));
        Self { dir, log }
    }

    fn command(&self, language: &str) -> Command {
        let config = self.dir.join("greeter.json");
        let text = json!({
            "language": language,
            "utc_offset": 2,
            "session_dirs": [self.dir.join("wayland-sessions")],
            "state_file": self.dir.join("state/last.json"),
        });
        fs::write(&config, text.to_string()).unwrap();
        let mut c = Command::new(BIN);
        c.arg("--greeter")
            .arg("--greeter-config")
            .arg(config)
            .env("GREETD_SOCK", self.dir.join("sock"));
        c
    }
}

impl Drop for Setup {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn login_shows_prayer_times_and_starts_the_chosen_session() {
    let s = Setup::new("greeter");
    let mut t = Terminal::start(s.command("en"));
    t.answer("User (name", "maryam");
    t.answer("Password:", "wrong password");
    t.answer("Login failed.", "");
    // An empty name asks again.
    t.answer("User (name", "maryam");
    t.answer("Password:", "correct horse");
    t.answer("Code:", "123456");
    t.answer("Session [1]:", "2");
    assert!(t.child.wait().unwrap().success(), "{}", t.text());

    let text = t.text();
    for part in [
        "As-salamu alaykum",
        "Fajr",
        "Maghrib",
        "Next prayer:",
        "1) Halal Desktop",
    ] {
        assert!(text.contains(part), "no {} in {}", part, text);
    }
    // Passwords are not shown, the code is, and PAM cannot control the screen.
    assert!(!text.contains("correct horse") && !text.contains("wrong password"));
    assert!(text.contains("123456") && text.contains("Touch [2J your key."));

    let log = s.log.lock().unwrap();
    let kinds: Vec<&str> = log.iter().map(|r| r["type"].as_str().unwrap()).collect();
    let answer = "post_auth_message_response";
    let expected = ["create_session", answer, "cancel_session"];
    assert_eq!(kinds[..3], expected);
    assert_eq!(
        kinds[3..],
        ["create_session", answer, answer, answer, "start_session"]
    );
    let start = log.last().unwrap();
    assert_eq!(start["cmd"], json!(["/usr/bin/sway", "--start"]));
    let env = start["env"].as_array().unwrap();
    assert!(env.contains(&json!("XDG_SESSION_TYPE=wayland")));
    assert!(env.contains(&json!("XDG_CURRENT_DESKTOP=X")));
    drop(log);

    // The next time, Enter is enough for the same user and session.
    let mut t = Terminal::start(s.command("ar"));
    t.answer("[maryam]:", "");
    t.answer("Password:", "correct horse");
    t.answer("Code:", "123456");
    t.answer("[2]:", "");
    assert!(t.child.wait().unwrap().success(), "{}", t.text());
    assert!(t.text().contains("السلام عليكم ورحمة الله وبركاته"));
    let log = s.log.lock().unwrap();
    assert_eq!(log.last().unwrap()["cmd"][0], "/usr/bin/sway");
    assert_eq!(log[8]["username"], "maryam");
}

#[test]
fn greeter_needs_greetd() {
    let o = Command::new(BIN)
        .arg("--greeter")
        .env_remove("GREETD_SOCK")
        .output()
        .unwrap();
    assert!(!o.status.success());
    assert!(String::from_utf8_lossy(&o.stderr).contains("GREETD_SOCK"));
}

#[test]
fn greetd_configuration_is_written_to_the_given_root() {
    let s = Setup::new("install");
    let o = Command::new(BIN)
        .arg("--greeter-install")
        .arg("--target-root")
        .arg(&s.dir)
        .args(["--vt", "7"])
        .output()
        .unwrap();
    assert!(o.status.success());
    let text = fs::read_to_string(s.dir.join("etc/greetd/config.toml")).unwrap();
    assert!(text.contains("vt = 7"));
    assert!(text.contains("command = \"/usr/local/bin/halaldm --greeter\""));
}
