use std::time::Duration;

fn timeouts() -> [Duration; 4] {
    [
        Duration::from_secs(60),
        Duration::from_millis(5000),
        std::time::Duration::from_micros(2_000_000),
        Duration::from_secs(3600),
    ]
}
