const LIMIT: u32 = 2 + 3;

fn total(a: u32, b: u32) -> Option<u32> {
    a.checked_add(b)
}

fn bits(a: u32) -> u32 {
    a & 0xff
}

fn notes() {
    let note = "a + b * c";
    // a + b * c
    let _ = note;
}

fn exact(a: f64, b: Wrapping<u32>, c: std::num::Saturating<u8>, x: u32) {
    let _ = a * a;
    let _ = x as f64 / a;
    let _ = 1.5 * a;
    let _ = b + b;
    let _ = c + c;
    let _ = x / 2;
    let _ = x % 3;
    let _ = x + 0;
    let _ = x - 0;
    let _ = x * 1;
}

fn summed(a: f64, b: f64, c: f64) -> f64 {
    a * b + b * c
}

fn joined(name: String, other: &str) -> String {
    name + " and " + other
}

fn appended(mut text: String, tail: String) -> String {
    text += &tail;
    text + &tail
}

fn divided_by_hex(x: u32) -> u32 {
    x / 0x1F
}

fn summed(n: u32) {
    let (mut count, mut total) = (0, 0.0);
    total += n;
}
