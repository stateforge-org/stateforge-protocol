//! Wire representation of SFP SHA-256 fingerprints.

use sha2::{Digest, Sha256};

/// Hash a preimage and return its `sha256:`-prefixed lowercase hex digest.
pub fn sha256_fingerprint(preimage: &[u8]) -> String {
    format!("sha256:{:x}", Sha256::digest(preimage))
}
