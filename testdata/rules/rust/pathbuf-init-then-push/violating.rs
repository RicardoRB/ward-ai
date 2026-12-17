use std::path::PathBuf;

fn path() -> PathBuf {
    let mut path = PathBuf::new();
    path.push("data");
    path.push("file");
    path
}
