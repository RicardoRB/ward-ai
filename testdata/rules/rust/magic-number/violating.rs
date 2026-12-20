use std::time::Duration;

fn expires(age: u64) -> bool {
    age > 86400 * 7
}

fn pause() -> Duration {
    Duration::from_secs(30)
}

fn scale(x: f64) -> f64 {
    x * 3.14159
}

fn modulo(x: u32) -> u32 {
    x % 97
}

fn negative(x: i32) -> i32 {
    x + -5
}

fn typed(x: u64) -> u64 {
    x + 1_500u64
}

fn limit(len: usize) -> bool {
    len > 255
}

fn show() {
    println!("{}", 42);
}

fn inside_let(x: u32) -> u32 {
    let doubled = x * 17;
    doubled
}

fn items() {
    let retries = Some(3).map(|n: u32| n + 4);
    let _ = retries;
}

fn width_as_limit(len: usize) -> Vec<u8> {
    if len > 64 {
        return Vec::new();
    }
    Vec::with_capacity(32)
}

fn tail(parts: &[u8]) -> &[u8] {
    &parts[7..]
}

fn near_serializer(writer: &mut Writer) {
    writer.serialize_items(5);
    writer.push(Some(4));
}
