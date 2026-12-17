use std::fs::OpenOptions;

pub fn both(path: &str) {
    let _ = OpenOptions::new().append(true).truncate(true).open(path);
}

pub fn reversed(path: &str) {
    let _ = std::fs::OpenOptions::new().truncate(true).append(true).open(path);
}
