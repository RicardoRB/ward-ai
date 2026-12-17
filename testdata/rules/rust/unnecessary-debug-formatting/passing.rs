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
