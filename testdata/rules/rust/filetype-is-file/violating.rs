use std::fs;

pub fn skips(path: &str) -> bool {
    let meta = fs::metadata(path).unwrap();
    !meta.file_type().is_file()
}
