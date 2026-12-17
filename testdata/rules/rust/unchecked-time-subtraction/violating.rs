use std::time::{Duration, Instant, SystemTime};

fn earlier() -> Instant {
    Instant::now() - Duration::from_secs(60)
}

fn wall() -> SystemTime {
    SystemTime::now() - std::time::Duration::from_millis(5)
}
