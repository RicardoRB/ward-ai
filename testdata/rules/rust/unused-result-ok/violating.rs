fn save(path: &str) {
    std::fs::remove_file(path).ok();
}

fn flush(out: &mut impl std::io::Write) {
    out.flush().ok();
}
