use std::fs;

fn make(path: &str) -> std::io::Result<()> {
    fs::create_dir(path)
}

fn make_std(path: &str) -> std::io::Result<()> {
    std::fs::create_dir(path)
}
// stays high certainty: fs::create_dir is a path call
