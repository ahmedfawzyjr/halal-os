//! Runs the system tools that talk to hardware.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// Where tools are looked up. `$PATH` is not used: during a login, other
/// people may have a say in it.
pub struct Tools {
    pub dir: PathBuf,
    /// People need time to find and touch the key or the reader.
    pub timeout: Duration,
}

impl Default for Tools {
    fn default() -> Self {
        Self {
            dir: "/usr/bin".into(),
            timeout: Duration::from_secs(30),
        }
    }
}

/// Ends the tool if it is still running, for example after a timeout.
struct Guard(Child);

impl Drop for Guard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

impl Tools {
    pub fn path(&self, program: &str) -> Result<PathBuf, String> {
        let path = self.dir.join(program);
        if path.is_file() {
            Ok(path)
        } else {
            Err(format!("{} is not installed", program))
        }
    }

    /// Returns the output if the tool succeeds in time.
    pub fn run(&self, program: &str, args: &[&str], input: &str) -> Result<String, String> {
        let child = Command::new(self.path(program)?)
            .args(args)
            .env("LC_ALL", "C")
            .env("PATH", "/usr/sbin:/usr/bin:/sbin:/bin")
            .current_dir(Path::new("/"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("{}: {}", program, e))?;
        let mut child = Guard(child);
        if let Some(mut stdin) = child.0.stdin.take() {
            // If the tool stops reading, its exit status says why.
            let _ = stdin.write_all(input.as_bytes());
        }
        // Read on threads, so that a full pipe cannot block the tool.
        let reader = |pipe: Option<Box<dyn Read + Send>>| {
            let (send, receive) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let mut text = Vec::new();
                if let Some(p) = pipe {
                    let _ = p.take(64 * 1024).read_to_end(&mut text);
                }
                let _ = send.send(String::from_utf8_lossy(&text).into_owned());
            });
            receive
        };
        let out = reader(child.0.stdout.take().map(|p| Box::new(p) as _));
        let err = reader(child.0.stderr.take().map(|p| Box::new(p) as _));
        let end = Instant::now() + self.timeout;
        let status = loop {
            if let Some(s) = child.0.try_wait().map_err(|e| e.to_string())? {
                break s;
            }
            if Instant::now() > end {
                return Err(format!("{} took too long", program));
            }
            std::thread::sleep(Duration::from_millis(20));
        };
        let text = |r: std::sync::mpsc::Receiver<String>| {
            r.recv_timeout(Duration::from_secs(2)).unwrap_or_default()
        };
        let (out, err) = (text(out), text(err));
        if status.success() {
            Ok(out)
        } else {
            Err(format!("{} failed: {}", program, err.trim()))
        }
    }
}
