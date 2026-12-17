use std::fs;

fn make(path: &str) -> std::io::Result<()> {
    fs::create_dir_all(path)
}

fn text() -> &'static str {
    "fs::create_dir(path)"
}
// fs::create_dir(path)
