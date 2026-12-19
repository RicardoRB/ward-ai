use std::path::{Path, PathBuf};

pub fn show(path: &Path) {
    println!("{:?}", path);
}

pub fn message(file: PathBuf) -> String {
    format!("opened {:?} of {}", file, 1)
}

pub fn named(file: &Path) -> String {
    format!("{shown:?}", shown = file)
}

pub fn captured(path: &Path) -> String {
    format!("at {path:?}")
}

pub fn captured_owned(file: PathBuf) {
    println!("{file:?} {}", 1);
}
