use std::time::Duration;

fn timeouts(extra: u64) -> [Duration; 4] {
    let text = "Duration::from_secs(60)";
    // Duration::from_secs(60)
    let _ = text;
    [
        Duration::from_secs(45),
        Duration::from_millis(1500),
        Duration::from_secs(extra),
        Duration::from_nanos(1),
    ]
}
