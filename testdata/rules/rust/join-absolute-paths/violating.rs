use std::path::{Path, PathBuf};

fn build(base: &Path) -> PathBuf {
    base.join("/data")
}
