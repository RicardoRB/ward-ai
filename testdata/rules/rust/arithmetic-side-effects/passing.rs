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
