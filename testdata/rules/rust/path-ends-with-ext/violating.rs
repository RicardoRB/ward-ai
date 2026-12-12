use std::path::{Path, PathBuf};

pub fn is_rust(name: &str) -> bool {
    Path::new(name).ends_with(".rs")
}

pub fn is_toml(name: &str) -> bool {
    PathBuf::from(name).ends_with(".toml")
}
