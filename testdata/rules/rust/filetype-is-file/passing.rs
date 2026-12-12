use std::fs;

pub fn keeps(path: &str) -> bool {
    let text = "!meta.file_type().is_file()";
    // !meta.file_type().is_file()
    let _ = text;
    let meta = fs::metadata(path).unwrap();
    meta.file_type().is_file() || !meta.file_type().is_dir() || !meta.is_file()
}
