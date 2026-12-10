//! Where the fixtures of 0.12.x are.

use std::path::{Path, PathBuf};

/// `testdata`, which holds the fixtures 0.12.x runs.
pub fn fixtures_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata")
}
