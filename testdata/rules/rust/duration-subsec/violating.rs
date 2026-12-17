use std::time::Duration;

fn parts(d: Duration) -> (u32, u32, u32) {
    (d.subsec_micros() / 1000, d.subsec_nanos() / 1_000_000, d.subsec_nanos() / 1_000)
}
