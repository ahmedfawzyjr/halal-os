//! Login screen for greetd: an Islamic greeting, the prayer times, a list of
//! users and sessions, and the conversation with PAM.

use crate::greetd::{Connection, MessageKind, Request, Response};
use crate::prayer::CalculationMethod;
use crate::{now_unix, write_private, AdhanScheduler};
use serde::Deserialize;
use std::fs;
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

/// From `/etc/halaldm/greeter.json`. Every value has a default.
#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub latitude: f64,
    pub longitude: f64,
    /// Hours from UTC. Without it, the system's time zone is used.
    pub utc_offset: Option<f64>,
    pub method: String,
    /// `ar`, `en`, or `auto`: Arabic where the terminal can show it.
    pub language: String,
    /// Session to start if the user chooses none.
    pub session: Option<String>,
    pub session_dirs: Vec<PathBuf>,
    /// Remembers the last user and session.
    pub state_file: Option<PathBuf>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            latitude: 30.0444,
            longitude: 31.2357,
            utc_offset: None,
            method: "egyptian".into(),
            language: "auto".into(),
            session: None,
            session_dirs: vec![
                "/usr/share/wayland-sessions".into(),
                "/usr/share/xsessions".into(),
            ],
            state_file: Some("/var/cache/halaldm/last.json".into()),
        }
    }
}

impl Config {
    /// A broken file must not lock everyone out, so it gives a warning.
    pub fn load(path: &Path) -> (Self, Option<String>) {
        match fs::read(path) {
            Ok(raw) => match serde_json::from_slice(&raw) {
                Ok(c) => (c, None),
                Err(e) => (Self::default(), Some(format!("{}: {}", path.display(), e))),
            },
            Err(_) => (Self::default(), None),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DesktopSession {
    pub id: String,
    pub name: String,
    pub command: Vec<String>,
    pub x11: bool,
    pub desktops: String,
}

/// Splits an `Exec` value as the desktop entry rules say, without a shell.
fn split_exec(text: &str) -> Option<Vec<String>> {
    let (mut words, mut word) = (Vec::new(), None::<String>);
    let mut quoted = false;
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                quoted = !quoted;
                word.get_or_insert_default();
            }
            '\\' if quoted => word.get_or_insert_default().push(chars.next()?),
            ' ' | '\t' if !quoted => words.extend(word.take()),
            '%' => {
                // Field codes name files to open, which a session has none of.
                if chars.next()? == '%' {
                    word.get_or_insert_default().push('%');
                }
            }
            c => word.get_or_insert_default().push(c),
        }
    }
    words.extend(word);
    (!quoted && !words.is_empty()).then_some(words)
}

fn parse_session(id: &str, text: &str, x11: bool) -> Option<DesktopSession> {
    let mut section = "";
    let (mut name, mut exec, mut desktops) = (None, None, String::new());
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            section = line;
        } else if section == "[Desktop Entry]" {
            match line.split_once('=').map(|(k, v)| (k.trim(), v.trim())) {
                Some(("Name", v)) => name = Some(v.to_string()),
                Some(("Exec", v)) => exec = split_exec(v),
                Some(("DesktopNames", v)) => {
                    desktops = v.trim_end_matches(';').replace(';', ":");
                }
                Some(("Hidden" | "NoDisplay", "true")) => return None,
                _ => {}
            }
        }
    }
    Some(DesktopSession {
        id: id.to_string(),
        name: name?,
        command: exec?,
        x11,
        desktops,
    })
}

pub fn find_sessions(dirs: &[PathBuf]) -> Vec<DesktopSession> {
    let mut out: Vec<DesktopSession> = Vec::new();
    for dir in dirs {
        let x11 = dir.ends_with("xsessions");
        let mut files: Vec<PathBuf> = fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "desktop"))
            .collect();
        files.sort();
        for f in files {
            let id = f.file_stem().unwrap_or_default().to_string_lossy();
            let text = fs::read_to_string(&f).unwrap_or_default();
            out.extend(parse_session(&id, &text, x11));
        }
    }
    out
}

impl DesktopSession {
    fn request(&self) -> Request {
        let mut cmd = self.command.clone();
        if self.x11 {
            // greetd starts no X server. `startx` needs an absolute path to
            // take its first argument as the program.
            cmd.splice(0..0, ["startx".to_string(), "/usr/bin/env".to_string()]);
        }
        let mut env = vec![
            format!(
                "XDG_SESSION_TYPE={}",
                if self.x11 { "x11" } else { "wayland" }
            ),
            format!("XDG_SESSION_DESKTOP={}", self.id),
        ];
        if !self.desktops.is_empty() {
            env.push(format!("XDG_CURRENT_DESKTOP={}", self.desktops));
        }
        Request::StartSession { cmd, env }
    }
}

/// People, as opposed to system accounts, in `/etc/passwd`.
pub fn human_users(passwd: &str) -> Vec<String> {
    passwd
        .lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.split(':').collect();
            let uid: u32 = f.get(2)?.parse().ok()?;
            let shell = f.get(6)?;
            let usable = !shell.ends_with("/nologin") && !shell.ends_with("/false");
            ((1000..60000).contains(&uid) && usable).then(|| f[0].to_string())
        })
        .collect()
}

/// Text from PAM or files must not control the terminal.
fn printable(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}

struct Clock {
    hour: u32,
    minute: u32,
    year: i32,
    month: u32,
    day: u32,
    offset: f64,
}

fn clock(unix: u64, utc_offset: Option<f64>) -> Clock {
    let offset = utc_offset.unwrap_or_else(|| {
        let time = unix as libc::time_t;
        let mut tm: libc::tm = unsafe { std::mem::zeroed() };
        unsafe { libc::localtime_r(&time, &mut tm) };
        tm.tm_gmtoff as f64 / 3600.0
    });
    let local = (unix as i64 + (offset * 3600.0).round() as i64).max(0) as u64;
    let (year, month, day) = crate::civil_from_unix(local);
    Clock {
        hour: (local % 86_400 / 3600) as u32,
        minute: (local % 3600 / 60) as u32,
        year,
        month,
        day,
        offset,
    }
}

/// The screen above the prompts.
pub fn header(config: &Config, unix: u64, arabic: bool) -> String {
    let c = clock(unix, config.utc_offset);
    let prayers = AdhanScheduler::from_location(
        config.latitude,
        config.longitude,
        c.offset,
        c.year,
        c.month,
        c.day,
        CalculationMethod::from_name(&config.method),
    )
    .prayers;
    let now = c.hour * 60 + c.minute;
    let at = |h: u32, m: u32| h * 60 + m;
    let next = prayers
        .iter()
        .position(|p| at(p.hour, p.minute) > now)
        .unwrap_or(0);
    let wait = (at(prayers[next].hour, prayers[next].minute) + 1440 - now) % 1440;
    let mut out = String::new();
    if arabic {
        out += "السلام عليكم ورحمة الله وبركاته\nبسم الله الرحمن الرحيم\n\n";
    } else {
        out += "As-salamu alaykum wa rahmatullahi wa barakatuh\n\
                Bismillah ir-Rahman ir-Rahim\n\n";
    }
    out += &format!(
        "Halal OS   {:04}-{:02}-{:02}   {:02}:{:02}\n\n",
        c.year, c.month, c.day, c.hour, c.minute
    );
    for (i, p) in prayers.iter().enumerate() {
        let name = if arabic { p.name_ar } else { p.name_en };
        let mark = if i == next { ">" } else { " " };
        out += &format!("  {} {:02}:{:02}  {}\n", mark, p.hour, p.minute, name);
    }
    let (h, m) = (wait / 60, wait % 60);
    if arabic {
        out += &format!(
            "\nالصلاة القادمة: {} بعد {}:{:02}\n",
            prayers[next].name_ar, h, m
        );
    } else {
        out += &format!(
            "\nNext prayer: {} in {}:{:02}\n",
            prayers[next].name_en, h, m
        );
    }
    out
}

/// Turns off what the keyboard shows, and back on when dropped.
struct HiddenInput(Option<libc::termios>);

impl HiddenInput {
    fn new() -> Self {
        unsafe {
            let mut t: libc::termios = std::mem::zeroed();
            if libc::tcgetattr(0, &mut t) != 0 {
                return Self(None);
            }
            let old = t;
            t.c_lflag &= !libc::ECHO;
            t.c_lflag |= libc::ECHONL;
            libc::tcsetattr(0, libc::TCSAFLUSH, &t);
            Self(Some(old))
        }
    }
}

impl Drop for HiddenInput {
    fn drop(&mut self) {
        if let Some(t) = &self.0 {
            unsafe { libc::tcsetattr(0, libc::TCSANOW, t) };
        }
    }
}

fn prompt(text: &str, secret: bool) -> Result<String, String> {
    let _hidden = secret.then(HiddenInput::new);
    print!("{}", text);
    io::stdout().flush().map_err(|e| e.to_string())?;
    let mut line = String::new();
    let n = io::stdin()
        .lock()
        .read_line(&mut line)
        .map_err(|e| e.to_string())?;
    if n == 0 {
        return Err("The terminal was closed".into());
    }
    Ok(line.trim_end_matches(['\n', '\r']).to_string())
}

#[derive(Default, Deserialize, serde::Serialize)]
struct Last {
    user: Option<String>,
    session: Option<String>,
}

struct Screen {
    config: Config,
    arabic: bool,
    users: Vec<String>,
    sessions: Vec<DesktopSession>,
    last: Last,
    /// Shown above the next prompt.
    notice: String,
}

impl Screen {
    fn say<'a>(&self, en: &'a str, ar: &'a str) -> &'a str {
        if self.arabic {
            ar
        } else {
            en
        }
    }

    fn show(&mut self) {
        // Clears the terminal and goes to its top.
        println!(
            "\x1b[2J\x1b[H{}",
            header(&self.config, now_unix(), self.arabic)
        );
        for (i, u) in self.users.iter().enumerate() {
            println!("  {}) {}", i + 1, printable(u));
        }
        if !self.notice.is_empty() {
            println!("\n{}", printable(&std::mem::take(&mut self.notice)));
        }
        println!();
    }

    fn choose_user(&mut self) -> Result<Option<String>, String> {
        let known = self.last.user.clone().unwrap_or_default();
        let hint = if known.is_empty() {
            String::new()
        } else {
            format!(" [{}]", printable(&known))
        };
        let text = self.say(
            "User (name or number, :reboot, :poweroff)",
            "المستخدم (الاسم أو الرقم، :reboot، :poweroff)",
        );
        let answer = prompt(&format!("{}{}: ", text, hint), false)?;
        let answer = answer.trim();
        if let Some(verb @ ("reboot" | "poweroff")) = answer.strip_prefix(':') {
            let done = Command::new("systemctl").arg(verb).status();
            if !done.is_ok_and(|s| s.success()) {
                self.notice = format!("{} failed", verb);
            }
            return Ok(None);
        }
        let by_number = answer
            .parse::<usize>()
            .ok()
            .and_then(|n| self.users.get(n.checked_sub(1)?));
        let user = match (answer, by_number) {
            ("", _) => known,
            (_, Some(u)) => u.clone(),
            (name, None) => name.to_string(),
        };
        Ok((!user.is_empty()).then_some(user))
    }

    fn choose_session(&self) -> Result<DesktopSession, String> {
        let preferred = [&self.last.session, &self.config.session]
            .into_iter()
            .flatten()
            .find_map(|id| self.sessions.iter().position(|s| s.id == *id))
            .unwrap_or(0);
        if self.sessions.len() > 1 {
            for (i, s) in self.sessions.iter().enumerate() {
                println!("  {}) {}", i + 1, printable(&s.name));
            }
            let text = self.say("Session", "الجلسة");
            loop {
                let answer = prompt(&format!("{} [{}]: ", text, preferred + 1), false)?;
                if answer.trim().is_empty() {
                    break;
                }
                let number = answer.trim().parse::<usize>().ok();
                if let Some(s) = number.and_then(|n| self.sessions.get(n.checked_sub(1)?)) {
                    return Ok(s.clone());
                }
            }
        }
        self.sessions
            .get(preferred)
            .cloned()
            .ok_or_else(|| "No desktop session is installed".into())
    }

    /// Talks with PAM through greetd. `Ok(false)` means that the login failed
    /// and can be tried again.
    fn authenticate(&mut self, greetd: &mut Connection, user: &str) -> Result<bool, String> {
        let mut reply = greetd.ask(&Request::CreateSession {
            username: user.to_string(),
        })?;
        loop {
            let response = match reply {
                Response::Success => return Ok(true),
                Response::Error {
                    error_type,
                    description,
                } => {
                    self.notice = if error_type == "auth_error" {
                        self.say("Login failed.", "فشل تسجيل الدخول.").into()
                    } else {
                        description
                    };
                    greetd.ask(&Request::CancelSession)?;
                    return Ok(false);
                }
                Response::AuthMessage {
                    auth_message_type,
                    auth_message,
                } => {
                    let text = printable(&auth_message);
                    let text = text.trim_end();
                    match auth_message_type {
                        MessageKind::Visible => Some(prompt(&format!("{} ", text), false)?),
                        MessageKind::Secret => Some(prompt(&format!("{} ", text), true)?),
                        MessageKind::Info | MessageKind::Error => {
                            println!("{}", text);
                            None
                        }
                    }
                }
            };
            reply = greetd.ask(&Request::PostAuthMessageResponse { response })?;
        }
    }
}

/// Linux's own console has no Arabic letters and does not join them.
fn show_arabic(language: &str) -> bool {
    match language {
        "ar" => true,
        "en" => false,
        _ => {
            let var = |k: &str| std::env::var(k).unwrap_or_default();
            let locale = [var("LC_ALL"), var("LC_MESSAGES"), var("LANG")];
            let arabic = locale
                .iter()
                .find(|v| !v.is_empty())
                .is_some_and(|v| v.starts_with("ar"));
            arabic && var("TERM") != "linux"
        }
    }
}

/// Runs until a session is started. greetd replaces us with it then.
pub fn run(config: Config, warning: Option<String>) -> Result<(), String> {
    let socket = std::env::var_os("GREETD_SOCK")
        .ok_or("GREETD_SOCK is not set. This program is started by greetd.")?;
    let last = config
        .state_file
        .as_ref()
        .and_then(|p| serde_json::from_slice(&fs::read(p).ok()?).ok())
        .unwrap_or_default();
    let mut screen = Screen {
        arabic: show_arabic(&config.language),
        users: human_users(&fs::read_to_string("/etc/passwd").unwrap_or_default()),
        sessions: find_sessions(&config.session_dirs),
        last,
        notice: warning.unwrap_or_default(),
        config,
    };
    loop {
        screen.show();
        let Some(user) = screen.choose_user()? else {
            continue;
        };
        let mut greetd = Connection::open(Path::new(&socket))?;
        if !screen.authenticate(&mut greetd, &user)? {
            continue;
        }
        let session = match screen.choose_session() {
            Ok(s) => s,
            Err(e) => {
                greetd.ask(&Request::CancelSession)?;
                return Err(e);
            }
        };
        match greetd.ask(&session.request())? {
            Response::Success => {
                remember(&screen.config, user, session.id);
                return Ok(());
            }
            Response::Error { description, .. } => screen.notice = description,
            Response::AuthMessage { .. } => return Err("greetd asked again after the login".into()),
        }
        greetd.ask(&Request::CancelSession)?;
    }
}

/// Only a convenience, so a failure does not matter for the login.
fn remember(config: &Config, user: String, session: String) {
    if let Some(path) = &config.state_file {
        let last = Last {
            user: Some(user),
            session: Some(session),
        };
        if let Ok(data) = serde_json::to_vec(&last) {
            if let Err(e) = write_private(path, &data) {
                eprintln!("[halaldm] {}", e);
            }
        }
    }
}

/// Writes greetd's configuration. Debian's package runs greeters as `_greetd`.
pub fn install(root: &Path, binary: &str, vt: u32) -> Result<PathBuf, String> {
    let plain = |c: char| c.is_ascii_alphanumeric() || "/._-+".contains(c);
    if !binary.starts_with('/') || !binary.chars().all(plain) {
        return Err(format!("'{}' is not a usable program path", binary));
    }
    let dir = root.join("etc/greetd");
    fs::create_dir_all(&dir).map_err(|e| format!("{}: {}", dir.display(), e))?;
    let path = dir.join("config.toml");
    let text = format!(
        "[terminal]\nvt = {}\n\n[default_session]\ncommand = \"{} --greeter\"\nuser = \"_greetd\"\n",
        vt, binary
    );
    write_private(&path, text.as_bytes())?;
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).map_err(|e| e.to_string())?;
    // The greeter remembers the last user there.
    let tmpfiles = root.join("etc/tmpfiles.d");
    fs::create_dir_all(&tmpfiles)
        .and_then(|_| {
            fs::write(
                tmpfiles.join("halaldm.conf"),
                "d /var/cache/halaldm 0750 _greetd _greetd -\n",
            )
        })
        .map_err(|e| format!("{}: {}", tmpfiles.display(), e))?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_entries_are_read_without_a_shell() {
        let s = parse_session(
            "plasma",
            "[Desktop Entry]\nName=Plasma\nExec=/usr/bin/run --name \"My \\\"Desk\" %U 100%%\n\
             DesktopNames=KDE;Halal;\n[Desktop Action x]\nExec=other\n",
            false,
        )
        .unwrap();
        assert_eq!(s.command, ["/usr/bin/run", "--name", "My \"Desk", "100%"]);
        assert_eq!(s.desktops, "KDE:Halal");
        assert!(parse_session("x", "[Desktop Entry]\nName=X\nExec=\"a\n", false).is_none());
        let x = DesktopSession { x11: true, ..s };
        let Request::StartSession { cmd, env } = x.request() else {
            panic!()
        };
        assert_eq!(cmd[..3], ["startx", "/usr/bin/env", "/usr/bin/run"]);
        assert!(env.contains(&"XDG_SESSION_TYPE=x11".to_string()));
    }

    #[test]
    fn header_names_the_next_prayer() {
        let config = Config {
            utc_offset: Some(2.0),
            ..Config::default()
        };
        // 2026-12-26 in Cairo: 12:30, 23:30.
        let noon = header(&config, 1_798_281_000, false);
        assert!(noon.contains("2026-12-26   12:30"), "{}", noon);
        assert!(noon.contains("Next prayer: Asr"), "{}", noon);
        assert!(noon.contains("As-salamu alaykum"));
        let night = header(&config, 1_798_281_000 + 11 * 3600, true);
        assert!(night.contains("الصلاة القادمة: الفجر بعد 5:"), "{}", night);
        assert!(night.contains("السلام عليكم"));
    }

    #[test]
    fn only_people_are_listed_and_text_is_made_harmless() {
        let passwd = "root:x:0:0::/root:/bin/bash\nali:x:1000:1000::/home/ali:/bin/bash\n\
                      svc:x:1001:1001::/:/usr/sbin/nologin\nnobody:x:65534:65534::/:/bin/sh\n";
        assert_eq!(human_users(passwd), ["ali"]);
        assert_eq!(printable("a\x1b[2Jb"), "a [2Jb");
    }
}
