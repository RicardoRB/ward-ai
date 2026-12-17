use std::fs::OpenOptions;

fn open(path: &str) -> std::io::Result<std::fs::File> {
    OpenOptions::new().write(true).append(true).open(path)
}
