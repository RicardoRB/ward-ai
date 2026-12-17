use std::fmt;
use std::path::{Path, PathBuf};

pub fn display(path: &Path) {
    println!("{}", path.display());
}

pub fn text(name: &str, files: Vec<PathBuf>) -> String {
    format!("{:?} {:?} {}", name, files, 1)
}

pub struct Location(PathBuf);

impl fmt::Debug for Location {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "Location({:?})", self.0)
    }
}

pub fn unknown(path: &Missing) {
    println!("{:?}", path);
}

pub fn captured_name(name: &str, path: &Path) -> String {
    format!("{name:?} {}", path.display())
}

pub fn captured_display(path: &Path) -> String {
    format!("{path}", path = path.display())
}

pub fn shadowed(path: &Path) -> String {
    let path = path.display().to_string();
    format!("{path:?}")
}

pub fn named_over_captured(path: &Path, other: &str) -> String {
    format!("{path:?}", path = other)
}
