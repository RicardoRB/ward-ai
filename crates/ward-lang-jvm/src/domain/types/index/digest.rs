//! The SHA-256 of the keys and digests of the index, as lowercase hexadecimal.
use sha2::{Digest, Sha256};
use std::fmt::Write;

pub(super) fn sha256(text: &str) -> String {
    Sha256::digest(text.as_bytes()).iter().fold(String::new(), |mut out, byte| {
        // Writing to a String cannot fail.
        let _ = write!(out, "{byte:02x}");
        out
    })
}
