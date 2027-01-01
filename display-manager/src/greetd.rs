//! The greetd protocol: JSON messages with their length in front.

use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;

/// More than any real message, so that a wrong length cannot fill the memory.
const MAX_MESSAGE: u32 = 1 << 20;

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Request {
    CreateSession { username: String },
    PostAuthMessageResponse { response: Option<String> },
    StartSession { cmd: Vec<String>, env: Vec<String> },
    CancelSession,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MessageKind {
    Visible,
    Secret,
    Info,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Response {
    Success,
    Error {
        error_type: String,
        description: String,
    },
    AuthMessage {
        auth_message_type: MessageKind,
        auth_message: String,
    },
}

pub struct Connection(UnixStream);

impl Connection {
    pub fn open(path: &Path) -> Result<Self, String> {
        UnixStream::connect(path)
            .map(Self)
            .map_err(|e| format!("greetd at {}: {}", path.display(), e))
    }

    pub fn ask(&mut self, request: &Request) -> Result<Response, String> {
        let data = serde_json::to_vec(request).map_err(|e| e.to_string())?;
        let mut message = (data.len() as u32).to_ne_bytes().to_vec();
        message.extend(data);
        let failed = |e: std::io::Error| format!("greetd: {}", e);
        self.0.write_all(&message).map_err(failed)?;
        let mut length = [0; 4];
        self.0.read_exact(&mut length).map_err(failed)?;
        let length = u32::from_ne_bytes(length);
        if length > MAX_MESSAGE {
            return Err("greetd sent a message that is too long".into());
        }
        let mut data = vec![0; length as usize];
        self.0.read_exact(&mut data).map_err(failed)?;
        serde_json::from_slice(&data).map_err(|e| format!("greetd: {}", e))
    }
}
