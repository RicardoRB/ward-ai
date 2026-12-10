//! Application layer: orchestrates domain contracts, never names infrastructure.

mod cached;
mod digest;

pub use cached::{CachedScopes, CachedTypeFacts, LastScopes};
pub use digest::{DigestHasher, sha256};
