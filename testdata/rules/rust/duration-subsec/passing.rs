use std::time::Duration;

fn parts(d: Duration) -> (u32, u32, u128) {
    let millis = d.subsec_millis();
    let tenths = d.subsec_micros() / 100_000;
    let secs = d.as_nanos() / 1_000_000;
    let text = "d.subsec_micros() / 1000";
    // d.subsec_micros() / 1000
    (millis, tenths + text.len() as u32, secs)
}
