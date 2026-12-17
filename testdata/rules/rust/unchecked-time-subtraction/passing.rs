use std::time::{Duration, Instant};

fn earlier() -> Option<Instant> {
    Instant::now().checked_sub(Duration::from_secs(60))
}

fn elapsed(start: Instant) -> Duration {
    Instant::now() - start
}

// Instant::now() - Duration::from_secs(60) in a comment
const NOTE: &str = "Instant::now() - Duration::from_secs(60)";
