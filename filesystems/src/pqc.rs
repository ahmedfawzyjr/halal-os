//! Pure-Rust Post-Quantum Cryptography Module (WOTS+ Winternitz w=16 over SHA-256)
//! Reference: NIST SP 800-208 / RFC 8391 Winternitz One-Time Signature concept.
//! Zero external C dependencies; uses SHA-256 hash chains and HMAC-SHA256 hybrid key mixing.

use hmac::{Hmac, Mac};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

type HmacSha256 = Hmac<Sha256>;

pub const WOTS_W: usize = 16;
pub const WOTS_LEN1: usize = 64; // 64 base-16 nibbles for a 256-bit SHA-256 message digest
pub const WOTS_LEN2: usize = 3; // Checksum max = 64 * 15 = 960 < 4096 = 16^3
pub const WOTS_LEN: usize = WOTS_LEN1 + WOTS_LEN2; // 67 chains

fn hex_encode(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{:02x}", b)).collect()
}

fn hex_decode(s: &str) -> Result<Vec<u8>, String> {
    let t = s.trim();
    if !t.len().is_multiple_of(2) {
        return Err("invalid hex length".into());
    }
    (0..t.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&t[i..i + 2], 16).map_err(|e| e.to_string()))
        .collect()
}

fn constant_time_eq(a: &str, b: &str) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.bytes().zip(b.bytes()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn sha256_bytes(data: &[u8]) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(data);
    let res = h.finalize();
    let mut out = [0u8; 32];
    out.copy_from_slice(&res);
    out
}

fn chain_hash(input: [u8; 32], steps: usize) -> [u8; 32] {
    let mut cur = input;
    for _ in 0..steps {
        cur = sha256_bytes(&cur);
    }
    cur
}

fn derive_sk_i(seed: &[u8], idx: usize) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(b"WOTS-SK:");
    h.update(seed);
    h.update((idx as u32).to_be_bytes());
    let res = h.finalize();
    let mut out = [0u8; 32];
    out.copy_from_slice(&res);
    out
}

fn message_digits(msg: &[u8]) -> [u8; WOTS_LEN] {
    let digest = sha256_bytes(msg);
    let mut digits = [0u8; WOTS_LEN];
    let mut csum: u32 = 0;
    for i in 0..32 {
        let hi = (digest[i] >> 4) & 0x0F;
        let lo = digest[i] & 0x0F;
        digits[i * 2] = hi;
        digits[i * 2 + 1] = lo;
        csum += (WOTS_W as u32 - 1) - hi as u32;
        csum += (WOTS_W as u32 - 1) - lo as u32;
    }
    digits[64] = ((csum >> 8) & 0x0F) as u8;
    digits[65] = ((csum >> 4) & 0x0F) as u8;
    digits[66] = (csum & 0x0F) as u8;
    digits
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WotsKeypair {
    pub algorithm: String,
    pub seed_hex: String,
    pub public_key_hex: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WotsPublicKey {
    pub algorithm: String,
    pub public_key_hex: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WotsSignature {
    pub algorithm: String,
    pub msg_sha256: String,
    pub chain_values_hex: Vec<String>,
}

pub fn wots_keygen() -> WotsKeypair {
    let mut seed = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut seed);
    let mut pk_hasher = Sha256::new();
    for i in 0..WOTS_LEN {
        let sk_i = derive_sk_i(&seed, i);
        let pk_i = chain_hash(sk_i, WOTS_W - 1);
        pk_hasher.update(pk_i);
    }
    let pk = pk_hasher.finalize();
    WotsKeypair {
        algorithm: "WOTS+-SHA256-w16".into(),
        seed_hex: hex_encode(&seed),
        public_key_hex: hex_encode(&pk),
    }
}

pub fn wots_sign(seed_hex: &str, msg: &[u8]) -> Result<WotsSignature, String> {
    let seed = hex_decode(seed_hex)?;
    if seed.len() != 32 {
        return Err("WOTS+ seed must be 32 bytes".into());
    }
    let digits = message_digits(msg);
    let mut values = Vec::with_capacity(WOTS_LEN);
    for (i, &d) in digits.iter().enumerate() {
        let sk_i = derive_sk_i(&seed, i);
        let sig_i = chain_hash(sk_i, d as usize);
        values.push(hex_encode(&sig_i));
    }
    Ok(WotsSignature {
        algorithm: "WOTS+-SHA256-w16".into(),
        msg_sha256: hex_encode(&sha256_bytes(msg)),
        chain_values_hex: values,
    })
}

pub fn wots_verify(public_key_hex: &str, msg: &[u8], sig: &WotsSignature) -> Result<bool, String> {
    if sig.chain_values_hex.len() != WOTS_LEN {
        return Err(format!(
            "Expected {} WOTS+ signature elements, got {}",
            WOTS_LEN,
            sig.chain_values_hex.len()
        ));
    }
    let digits = message_digits(msg);
    let mut pk_hasher = Sha256::new();
    for (i, &d) in digits.iter().enumerate() {
        let raw = hex_decode(&sig.chain_values_hex[i])?;
        let arr: [u8; 32] = raw
            .try_into()
            .map_err(|_| "WOTS+ chain element must be 32 bytes".to_string())?;
        let tip = chain_hash(arr, (WOTS_W - 1) - d as usize);
        pk_hasher.update(tip);
    }
    let computed_pk = hex_encode(&pk_hasher.finalize());
    Ok(constant_time_eq(
        &computed_pk,
        &public_key_hex.trim().to_ascii_lowercase(),
    ))
}

/// Domain-separated HKDF-style hybrid key mixer combining a classical 256-bit key
/// with a post-quantum 256-bit secret (`"halalfs-hybrid-pqc-v1"`).
pub fn hybrid_derive_key(classical_key: &[u8; 32], pqc_secret: &[u8; 32]) -> [u8; 32] {
    let mut extract = <HmacSha256 as Mac>::new_from_slice(b"halalfs-hybrid-pqc-v1").expect("HMAC");
    extract.update(classical_key);
    extract.update(pqc_secret);
    let prk = extract.finalize().into_bytes();

    let mut expand = <HmacSha256 as Mac>::new_from_slice(&prk).expect("HMAC");
    expand.update(b"AES-256-GCM-HYBRID-KEY");
    expand.update(&[0x01]);
    let okm = expand.finalize().into_bytes();
    let mut out = [0u8; 32];
    out.copy_from_slice(&okm);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wots_sign_verify_and_tamper_rejection() {
        let kp = wots_keygen();
        let msg = b"Halal OS AmanahFS Post-Quantum Merkle Root v2.0";
        let sig = wots_sign(&kp.seed_hex, msg).unwrap();
        assert_eq!(sig.chain_values_hex.len(), WOTS_LEN);
        assert!(wots_verify(&kp.public_key_hex, msg, &sig).unwrap());

        // 1-bit message tamper must fail
        let mut bad_msg = msg.to_vec();
        bad_msg[0] ^= 0x01;
        assert!(!wots_verify(&kp.public_key_hex, &bad_msg, &sig).unwrap());

        // Signature element tamper must fail
        let mut bad_sig = sig.clone();
        let mut elem = hex_decode(&bad_sig.chain_values_hex[0]).unwrap();
        elem[0] ^= 0x80;
        bad_sig.chain_values_hex[0] = hex_encode(&elem);
        assert!(!wots_verify(&kp.public_key_hex, msg, &bad_sig).unwrap());
    }

    #[test]
    fn hybrid_key_derivation_depends_on_both_secrets() {
        let c1 = [0x11u8; 32];
        let c2 = [0x22u8; 32];
        let p1 = [0xAAu8; 32];
        let p2 = [0xBBu8; 32];
        assert_eq!(hybrid_derive_key(&c1, &p1), hybrid_derive_key(&c1, &p1));
        assert_ne!(hybrid_derive_key(&c1, &p1), hybrid_derive_key(&c2, &p1));
        assert_ne!(hybrid_derive_key(&c1, &p1), hybrid_derive_key(&c1, &p2));
    }
}
