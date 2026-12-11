use std::fs::OpenOptions;

pub fn both(path: &str) {
    let _ = OpenOptions::new().append(true).truncate(true).open(path);
}

pub fn create_only(path: &str) {
    let _ = OpenOptions::new().create(true).open(path);
}

pub fn read_create(path: &str) {
    let _ = std::fs::OpenOptions::new().read(true).create_new(true).open(path);
}
