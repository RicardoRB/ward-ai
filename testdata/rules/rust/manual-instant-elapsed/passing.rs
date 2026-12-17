use std::time::Instant;

fn since(start: Instant) -> std::time::Duration {
    start.elapsed()
}

fn later(start: Instant) -> Instant {
    Instant::now()
}

fn text() -> &'static str {
    "Instant::now() - start"
}
// Instant::now() - start
