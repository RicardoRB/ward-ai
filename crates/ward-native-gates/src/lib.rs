//! The native gates of Ward that need no external tool: `license`, `sbom`, the dependency
//! inventory, `vulnerabilities`, `build-policy`, the coverage and CRAP readers, and `secrets`
//! (#1055). Layers as in the other crates: `infrastructure -> application -> domain`.
#![forbid(unsafe_code)]

pub mod application;
pub mod domain;
pub mod infrastructure;
