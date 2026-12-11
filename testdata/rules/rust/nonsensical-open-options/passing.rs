use std::fs::OpenOptions;

pub fn write_new(path: &str) {
    let _ = OpenOptions::new().write(true).create(true).open(path);
}

pub fn appending(path: &str) {
    let _ = OpenOptions::new().append(true).create(true).open(path);
}

pub fn truncating(path: &str) {
    let _ = OpenOptions::new().write(true).truncate(true).open(path);
}

pub fn read_only(path: &str) {
    let _ = OpenOptions::new().read(true).open(path);
}

// OpenOptions::new().append(true).truncate(true).open(path)
pub fn described() -> &'static str {
    "OpenOptions::new().append(true).truncate(true).open(path)"
}
