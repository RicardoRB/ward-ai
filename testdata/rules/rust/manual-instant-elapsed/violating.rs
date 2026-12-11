use std::time::Instant;

fn since(start: Instant) -> std::time::Duration {
    Instant::now() - start
}
