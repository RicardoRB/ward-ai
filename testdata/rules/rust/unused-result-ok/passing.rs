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

fn matched(path: &str) {
    if let Some(bytes) = std::fs::read(path).ok() {
        drop(bytes);
    }
}

fn propagated(path: &str) -> Option<()> {
    std::fs::remove_file(path).ok()?;
    Some(())
}

fn passed_on(path: &str) {
    consume(std::fs::remove_file(path).ok());
}

fn consume(_value: Option<()>) {}

fn user_method(session: &Session) {
    session.ok_count();
}

struct Session;

impl Session {
    fn ok_count(&self) -> usize {
        0
    }
}
