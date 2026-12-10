//! Drivers that run a built `ward` binary against real toolchains: the compatibility matrices
//! (`tests/*_matrix.rs`), the native smoke tests (`tests/native_smoke.rs`) and the live Spectral and
//! oasdiff parity runs (`tests/live_parity.rs`). Every driver is skipped unless an environment
//! variable names what it runs on, as the corpus tests are; the pure logic (CSV rows, cell
//! selection, expected gates, fixture edits) is unit-tested here and needs no toolchain.
#![forbid(unsafe_code)]

pub mod csv;
pub mod edits;
pub mod gates;
pub mod openapi;
pub mod process;
pub mod project;
// Pseudo-terminals are POSIX only; the native smoke test that uses them is `cfg(unix)` too.
#[cfg(unix)]
pub mod pty;
pub mod report;
pub mod scenario;
pub mod tree;

use std::path::PathBuf;

/// The shared test data of the repository.
pub fn testdata() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../testdata")
}

/// The Ward binary a driver runs: the file `WARD_BINARY` names.
///
/// # Panics
/// When the variable is unset or does not name an existing file.
pub fn ward_binary() -> PathBuf {
    let named = std::env::var("WARD_BINARY").expect("WARD_BINARY names the ward binary to run");
    let path = std::path::absolute(&named).expect("an absolute binary path");
    assert!(path.is_file(), "WARD_BINARY={named} is not a file; build it with cargo build --release -p ward-cli");
    path
}

/// The value of the variable that selects what a matrix driver runs, or `None` (the driver is
/// skipped) when it is unset or empty.
pub fn selected(variable: &str) -> Option<String> {
    match std::env::var(variable) {
        Ok(value) if !value.trim().is_empty() => Some(value.trim().to_owned()),
        _ => {
            eprintln!("skipped: set {variable} (and WARD_BINARY) to run this driver");
            None
        }
    }
}
