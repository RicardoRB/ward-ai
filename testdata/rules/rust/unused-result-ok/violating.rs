fn save(path: &str) {
    std::fs::remove_file(path).ok();
}

fn flush(out: &mut impl std::io::Write) {
    out.flush().ok();
}

fn parse(text: &str) {
    text.parse::<u32>().ok();
}

fn chained(path: &std::path::Path) {
    path.parent().map(|p| p.metadata()).unwrap().ok();
}

fn after_try(path: &str) -> Option<()> {
    std::fs::read(path)?.first().ok_or(()).ok();
    Some(())
}
