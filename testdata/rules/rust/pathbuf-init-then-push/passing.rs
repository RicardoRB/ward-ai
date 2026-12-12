use std::path::PathBuf;

fn path(name: &str) -> PathBuf {
    let mut path = PathBuf::from("data");
    path.push(name);
    path
}

fn dynamic(name: &str) -> PathBuf {
    let mut path = PathBuf::new();
    path.push(name);
    path
}

fn text() -> &'static str {
    // let mut p = PathBuf::new(); p.push("a");
    "let mut p = PathBuf::new(); p.push(\"a\");"
}
