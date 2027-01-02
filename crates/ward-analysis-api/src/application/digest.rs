//! The digest that keeps a source text out of a cache key.

use sha2::{Digest, Sha256};
use std::fmt::Write;

/// Hexadecimal characters of a SHA-256 digest.
const SHA256_HEX_LEN: usize = 64;

/// The SHA-256 of the UTF-8 bytes of `text`, as lowercase hexadecimal.
#[must_use]
pub fn sha256(text: &str) -> String {
    sha256_bytes(text.as_bytes()) // temporary: a small change for a CI run
}

/// The SHA-256 of `bytes`, as lowercase hexadecimal.
#[must_use]
pub fn sha256_bytes(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().fold(String::with_capacity(digest.len() * 2), |mut out, byte| {
        let _ = write!(out, "{byte:02x}");
        out
    })
}

/// A SHA-256 that values write to through [`std::hash::Hasher`], for the digest of what a cache
/// key holds that is not one text.
#[derive(Default, Clone)]
pub struct DigestHasher(Sha256);

impl DigestHasher {
    /// The digest of what was written, as lowercase hexadecimal.
    #[must_use]
    pub fn hex(self) -> String {
        self.0.finalize().iter().fold(String::with_capacity(SHA256_HEX_LEN), |mut out, byte| {
            let _ = write!(out, "{byte:02x}");
            out
        })
    }
}

impl std::hash::Hasher for DigestHasher {
    fn finish(&self) -> u64 {
        let digest = self.0.clone().finalize();
        u64::from_le_bytes([digest[0], digest[1], digest[2], digest[3], digest[4], digest[5], digest[6], digest[7]])
    }

    fn write(&mut self, bytes: &[u8]) {
        self.0.update(bytes);
    }
}

#[cfg(test)]
mod tests {
    use super::{DigestHasher, sha256};
    use std::hash::Hasher;

    #[test]
    fn the_hasher_digests_the_bytes_written_to_it() {
        let mut hasher = DigestHasher::default();
        hasher.write(b"ab");
        hasher.write(b"c");
        assert_eq!(hasher.hex(), sha256("abc"));
    }

    #[test]
    fn finish_gives_the_first_eight_bytes_of_the_digest_little_endian_and_keeps_writing() {
        let mut hasher = DigestHasher::default();
        hasher.write(b"abc");
        // The SHA-256 of "abc" starts with ba 78 16 bf 8f 01 cf ea.
        assert_eq!(hasher.finish(), 0xeacf_018f_bf16_78ba);
        hasher.write(b"d");
        assert_eq!(hasher.hex(), sha256("abcd"));
    }
}
