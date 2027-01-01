//! HTTPS downloads with certificate checking, a shared bandwidth limit and
//! hashing while the data arrives. Plain HTTP is accepted only for loopback.

use crate::{hex_encode, private_file};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::{Read, Write};
use std::net::IpAddr;
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use ureq::tls::{parse_pem, PemItem, RootCerts, TlsConfig};
use ureq::{http::Uri, Agent};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const STALL_TIMEOUT: Duration = Duration::from_secs(30);

/// Spreads bytes evenly over time. Every download thread shares one limiter,
/// so the limit holds for the whole operation and not for each file.
pub struct Limiter {
    bytes_per_sec: u64,
    next_free: Mutex<Instant>,
}

impl Limiter {
    pub fn new(limit_kbps: u64) -> Self {
        Self {
            bytes_per_sec: limit_kbps.saturating_mul(1024),
            next_free: Mutex::new(Instant::now()),
        }
    }

    /// Read size that keeps the pace smooth at low limits.
    fn chunk(&self, max: usize) -> usize {
        if self.bytes_per_sec == 0 {
            max
        } else {
            ((self.bytes_per_sec / 8) as usize).clamp(256, max)
        }
    }

    pub fn consume(&self, bytes: usize) {
        if self.bytes_per_sec == 0 {
            return;
        }
        let cost = Duration::from_secs_f64(bytes as f64 / self.bytes_per_sec as f64);
        let wake = {
            let mut next = self.next_free.lock().unwrap_or_else(|e| e.into_inner());
            *next = (*next).max(Instant::now()) + cost;
            *next
        };
        std::thread::sleep(wake.saturating_duration_since(Instant::now()));
    }
}

fn is_loopback(host: &str) -> bool {
    let bare = host.trim_start_matches('[').trim_end_matches(']');
    bare.eq_ignore_ascii_case("localhost")
        || bare.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback())
}

/// Accepts `https://` anywhere and `http://` only on this machine.
pub fn check_url(url: &str) -> Result<Uri, String> {
    let uri: Uri = url
        .parse()
        .map_err(|e| format!("Invalid URL '{}': {}", url, e))?;
    let host = uri
        .host()
        .filter(|h| !h.is_empty())
        .ok_or_else(|| format!("URL '{}' has no host", url))?;
    match uri.scheme_str() {
        Some("https") => Ok(uri),
        Some("http") if is_loopback(host) => Ok(uri),
        Some("http") => Err(format!(
            "Refusing unencrypted HTTP for '{}' (only loopback may use http)",
            host
        )),
        _ => Err(format!("URL '{}' must use https", url)),
    }
}

pub struct Client {
    remote: Agent,
    loopback: Agent,
    limiter: Limiter,
}

impl Client {
    pub fn new(limit_kbps: u64, ca_cert: Option<&Path>) -> Result<Self, String> {
        let mut tls = TlsConfig::builder();
        if let Some(path) = ca_cert {
            let pem = fs::read(path).map_err(|e| format!("Read CA certificate: {}", e))?;
            let mut certs = Vec::new();
            for item in parse_pem(&pem) {
                if let PemItem::Certificate(c) = item.map_err(|e| e.to_string())? {
                    certs.push(c);
                }
            }
            if certs.is_empty() {
                return Err(format!("No certificate found in {}", path.display()));
            }
            tls = tls.root_certs(RootCerts::new_with_certs(&certs));
        }
        let base = || {
            Agent::config_builder()
                .user_agent(concat!("halalpkg/", env!("CARGO_PKG_VERSION")))
                .timeout_connect(Some(CONNECT_TIMEOUT))
                .timeout_recv_response(Some(STALL_TIMEOUT))
                .timeout_per_read(Some(STALL_TIMEOUT))
        };
        Ok(Self {
            remote: base()
                .https_only(true)
                .max_redirects(5)
                .tls_config(tls.build())
                .build()
                .into(),
            // A local repository must not be reached through a proxy, and must
            // not be able to send us elsewhere.
            loopback: base().proxy(None).max_redirects(0).build().into(),
            limiter: Limiter::new(limit_kbps),
        })
    }

    fn open(&self, url: &str) -> Result<(impl Read, Option<u64>), String> {
        let uri = check_url(url)?;
        let agent = if uri.scheme_str() == Some("https") && !uri.host().is_some_and(is_loopback) {
            &self.remote
        } else {
            &self.loopback
        };
        // HTTPS on loopback still needs the configured certificates.
        let mut request = agent.get(uri.clone());
        if uri.scheme_str() == Some("https") {
            request = request
                .config()
                .tls_config(self.remote.config().tls_config().clone())
                .build();
        }
        let response = request.call().map_err(|e| format!("GET {}: {}", url, e))?;
        if !response.status().is_success() {
            return Err(format!("GET {}: HTTP {}", url, response.status()));
        }
        let body = response.into_body();
        let length = body.content_length();
        Ok((body.into_reader(), length))
    }

    fn pump(&self, url: &str, max: u64, mut sink: impl Write) -> Result<(u64, String), String> {
        let (mut reader, length) = self.open(url)?;
        if length.is_some_and(|l| l > max) {
            return Err(format!("{} is larger than the allowed {} bytes", url, max));
        }
        let mut buf = vec![0u8; self.limiter.chunk(64 * 1024)];
        let (mut total, mut hasher) = (0u64, Sha256::new());
        loop {
            let n = reader
                .read(&mut buf)
                .map_err(|e| format!("Download {}: {}", url, e))?;
            if n == 0 {
                break;
            }
            total += n as u64;
            if total > max {
                return Err(format!("{} is larger than the allowed {} bytes", url, max));
            }
            hasher.update(&buf[..n]);
            sink.write_all(&buf[..n]).map_err(|e| e.to_string())?;
            self.limiter.consume(n);
        }
        if length.is_some_and(|l| l != total) {
            return Err(format!("{} ended early after {} bytes", url, total));
        }
        Ok((total, hex_encode(&hasher.finalize())))
    }

    pub fn fetch_bytes(&self, url: &str, max: u64) -> Result<Vec<u8>, String> {
        let mut out = Vec::new();
        self.pump(url, max, &mut out)?;
        Ok(out)
    }

    /// Downloads to a file that must not exist yet. Returns size and SHA-256.
    pub fn fetch_file(&self, url: &str, dest: &Path, max: u64) -> Result<(u64, String), String> {
        let mut file = private_file(dest)?;
        let result = self.pump(url, max, &mut file);
        if result.is_err() {
            let _ = fs::remove_file(dest);
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_http_is_refused_outside_loopback() {
        for ok in [
            "https://repo.halalos.org/r",
            "http://127.0.0.1:8080/r",
            "http://localhost/r",
            "http://[::1]:9/r",
        ] {
            assert!(check_url(ok).is_ok(), "{}", ok);
        }
        for bad in [
            "http://repo.halalos.org/r",
            "http://127.0.0.1@evil.example/r",
            "http://127.0.0.1.evil.example/r",
            "http://localhost.evil.example/r",
            "ftp://127.0.0.1/r",
            "file:///etc/passwd",
            "",
        ] {
            assert!(check_url(bad).is_err(), "{}", bad);
        }
    }

    #[test]
    fn limiter_is_shared_between_threads() {
        let limiter = Limiter::new(100);
        let started = Instant::now();
        std::thread::scope(|s| {
            for _ in 0..4 {
                s.spawn(|| (0..5).for_each(|_| limiter.consume(2048)));
            }
        });
        // 40 KiB at 100 KiB/s must take about 0.4 s however many threads share it.
        let took = started.elapsed().as_secs_f64();
        assert!((0.38..2.0).contains(&took), "took {}", took);
    }
}
