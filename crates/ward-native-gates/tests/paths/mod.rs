//! Where the fixtures of 0.12.x are.

use std::path::{Path, PathBuf};

/// `ward-cli/src/test/resources`, which holds the fixtures 0.12.x runs.
pub fn fixtures_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ward-cli/src/test/resources")
}
