fn save(path: &str) -> Option<()> {
    std::fs::remove_file(path).ok()
}

fn bound(path: &str) {
    let _kept = std::fs::remove_file(path).ok();
}

fn handled(path: &str) {
    if std::fs::remove_file(path).is_err() {
        eprintln!("failed");
    }
}

fn text() -> &'static str {
    "file.ok();"
}
// file.ok();
