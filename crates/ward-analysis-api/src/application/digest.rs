//! The digest that keeps a source text out of a cache key.

use sha2::{Digest, Sha256};
use std::fmt::Write;

/// The SHA-256 of the UTF-8 bytes of `text`, as lowercase hexadecimal.
#[must_use]
pub fn sha256(text: &str) -> String {
    let digest = Sha256::digest(text.as_bytes());
    digest.iter().fold(String::with_capacity(digest.len() * 2), |mut out, byte| {
        let _ = write!(out, "{byte:02x}");
        out
    })
}
