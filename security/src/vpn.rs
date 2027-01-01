//! WireGuard client configuration with a kill switch.

use std::io::Write;
use std::process::{Command, Stdio};

/// WireGuard keys are 32 bytes in base64.
fn is_key(text: &str) -> bool {
    text.len() == 44
        && text.ends_with('=')
        && text[..43]
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'/')
}

fn is_endpoint(text: &str) -> bool {
    text.rsplit_once(':').is_some_and(|(host, port)| {
        !host.is_empty()
            && host
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b".-:[]".contains(&b))
            && port.parse::<u16>().is_ok_and(|p| p > 0)
    })
}

fn wg(arg: &str, input: &str) -> Result<String, String> {
    let mut child = Command::new("wg")
        .arg(arg)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Cannot run wg (package wireguard-tools): {}", e))?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(input.as_bytes());
    }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    let key = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if !out.status.success() || !is_key(&key) {
        return Err(format!("wg {} failed", arg));
    }
    Ok(key)
}

/// The kill switch lets only the tunnel, the loopback device and WireGuard's
/// own encrypted packets out. wg-quick marks the last kind with the fwmark.
/// The chain is loaded as a whole, so there is no moment without it.
const KILL_SWITCH: &str = "PostUp = printf 'table inet wg_killswitch\\ndelete table inet wg_killswitch\\ntable inet wg_killswitch {\\nchain output {\\ntype filter hook output priority 0; policy drop;\\noifname { \"lo\", \"%%s\" } accept\\nmeta mark %%s accept\\n}\\n}\\n' %i $(wg show %i fwmark) | nft -f -
PostDown = nft delete table inet wg_killswitch
";

/// Renders a configuration for `wg-quick`. Without `generate_key` it holds a
/// placeholder, which `wg-quick` refuses until it is replaced.
pub fn config(endpoint: &str, peer_key: &str, generate_key: bool) -> Result<String, String> {
    if !is_endpoint(endpoint) {
        return Err(format!("'{}' is not host:port", endpoint));
    }
    if !is_key(peer_key) {
        return Err("The peer's public key must be 32 bytes in base64".into());
    }
    let private = if generate_key {
        let key = wg("genkey", "")?;
        eprintln!("Public key for the server: {}", wg("pubkey", &key)?);
        key
    } else {
        "<REPLACE_WITH_CLIENT_PRIVATE_KEY>".into()
    };
    Ok(format!(
        "[Interface]\nPrivateKey = {}\nAddress = 10.66.66.2/32\nDNS = 1.1.1.3\n{}\n\
         [Peer]\nPublicKey = {}\nEndpoint = {}\nAllowedIPs = 0.0.0.0/0, ::/0\n\
         PersistentKeepalive = 25\n",
        private,
        KILL_SWITCH.replace("%%", "%"),
        peer_key,
        endpoint
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_cannot_add_lines_to_the_configuration() {
        let key = "xTIBA5rboUvnH4htodjb6e697QjLERt1NAB4mZqp8Dg=";
        assert!(config("vpn.example:51820", key, false).is_ok());
        assert!(config("[2001:db8::1]:51820", key, false).is_ok());
        assert!(config("vpn.example:51820\nPostUp = id", key, false).is_err());
        assert!(config("vpn.example", key, false).is_err());
        assert!(config("vpn.example:51820", "PUBKEY=", false).is_err());
    }
}
