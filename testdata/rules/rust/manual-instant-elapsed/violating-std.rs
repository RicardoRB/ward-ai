use std::time::{Duration, Instant};

fn since(start: Instant) -> Duration {
    Instant::now() - start
}

fn since_path(start: std::time::Instant) -> Duration {
    std::time::Instant::now() - start
}
