//! PIN key-derivation formats.
//!
//! `legacy_hash_pin` is retained only to verify and upgrade PINs written by
//! older builds. New PINs use the standard PBKDF2-HMAC-SHA256 construction.

use sha2::{Digest, Sha256};

pub(super) fn random_salt() -> String {
    use rand::Rng;
    let mut rng = rand::thread_rng();
    let bytes: Vec<u8> = (0..16).map(|_| rng.r#gen()).collect();
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub(super) fn legacy_hash_pin(pin: &str, salt: &str, iterations: u32) -> String {
    let mut current = Sha256::digest(format!("{salt}:{pin}").as_bytes()).to_vec();
    for _ in 0..iterations {
        let mut hasher = Sha256::new();
        hasher.update(&current);
        hasher.update(salt.as_bytes());
        current = hasher.finalize().to_vec();
    }
    hex(&current)
}

/// Standards-compatible PBKDF2-HMAC-SHA256 for one 32-byte output block.
pub(super) fn hash_pin(pin: &str, salt: &str, iterations: u32) -> String {
    debug_assert!(iterations > 0);
    let mut salt_block = Vec::with_capacity(salt.len() + 4);
    salt_block.extend_from_slice(salt.as_bytes());
    salt_block.extend_from_slice(&1u32.to_be_bytes());
    let mut block = hmac_sha256(pin.as_bytes(), &salt_block);
    let mut derived = block;
    for _ in 1..iterations {
        block = hmac_sha256(pin.as_bytes(), &block);
        for (output, value) in derived.iter_mut().zip(block) {
            *output ^= value;
        }
    }
    hex(&derived)
}

fn hmac_sha256(key: &[u8], message: &[u8]) -> [u8; 32] {
    const BLOCK_LEN: usize = 64;
    let mut block = [0u8; BLOCK_LEN];
    if key.len() > BLOCK_LEN {
        block[..32].copy_from_slice(&Sha256::digest(key));
    } else {
        block[..key.len()].copy_from_slice(key);
    }

    let mut inner = Sha256::new();
    for byte in block {
        inner.update([byte ^ 0x36]);
    }
    inner.update(message);
    let inner = inner.finalize();

    let mut outer = Sha256::new();
    for byte in block {
        outer.update([byte ^ 0x5c]);
    }
    outer.update(inner);
    outer.finalize().into()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}
