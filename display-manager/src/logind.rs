//! The sessions that are really running, as systemd-logind knows them.

use crate::factors::check_username;
use crate::tools::Tools;
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize)]
pub struct LiveSession {
    pub id: String,
    pub user: String,
    pub kind: String,
    pub seat: String,
    pub terminal: String,
    pub active: bool,
}

fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric())
}

pub fn sessions(tools: &Tools) -> Result<Vec<LiveSession>, String> {
    let list = tools.run(
        "loginctl",
        &["list-sessions", "--no-legend", "--no-pager"],
        "",
    )?;
    let mut out = Vec::new();
    for id in list
        .lines()
        .filter_map(|l| l.split_whitespace().next())
        .filter(|id| valid_id(id))
    {
        // The session may have ended since.
        let Ok(text) = tools.run("loginctl", &["show-session", id, "--no-pager"], "") else {
            continue;
        };
        let f: BTreeMap<&str, &str> = text.lines().filter_map(|l| l.split_once('=')).collect();
        let get = |k: &str| f.get(k).copied().unwrap_or_default().to_string();
        // Greeters and background services are not users' sessions.
        if get("Class") != "user" {
            continue;
        }
        out.push(LiveSession {
            id: id.to_string(),
            user: get("Name"),
            kind: get("Type"),
            seat: get("Seat"),
            terminal: get("TTY"),
            active: get("Active") == "yes",
        });
    }
    Ok(out)
}

/// Shows a user's running session, or the login screen for that user.
pub fn switch_to(tools: &Tools, user: &str) -> Result<String, String> {
    check_username(user)?;
    let running = sessions(tools)?
        .into_iter()
        .find(|s| s.user == user && !s.seat.is_empty());
    if let Some(s) = running {
        tools.run("loginctl", &["activate", &s.id], "")?;
        return Ok(format!("Switched to session {} of {}", s.id, user));
    }
    // LightDM's tool. It works only from inside a LightDM session.
    if tools.path("dm-tool").is_ok() && std::env::var_os("XDG_SEAT_PATH").is_some() {
        tools.run("dm-tool", &["switch-to-user", user], "")?;
        return Ok(format!("The login screen waits for {}", user));
    }
    Err(format!("{} has no running session on this computer", user))
}

pub fn lock(tools: &Tools) -> Result<(), String> {
    tools.run("loginctl", &["lock-sessions"], "").map(|_| ())
}
