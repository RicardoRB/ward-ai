// The two functions repeat these comment lines, which are not counted as code.
// The two functions repeat these comment lines, which are not counted as code.
// The two functions repeat these comment lines, which are not counted as code.
// The two functions repeat these comment lines, which are not counted as code.
pub fn compute(a: i64, b: i64) -> i64 {
    let x = a + b * 2 - a / 3 + b % 4 - a * b + 7;
    let y = x * x - a + b / 2 + x % 5 - 9;
    let z = y + x - a * 3 + b / 4 - x * 2 + 1;
    let w = z * 2 + y - x / 4 + a * 3 - b % 2 + 5;
    let v = w - z + y * 2 - x + a / 5 + b * 4 - 6;
    let u = v * 2 - w + z / 3 - y + x % 4 + a - b;
    x + y + z + w + v + u
}

// The two functions repeat these comment lines, which are not counted as code.
// The two functions repeat these comment lines, which are not counted as code.
// The two functions repeat these comment lines, which are not counted as code.
// The two functions repeat these comment lines, which are not counted as code.
pub fn compute_other(a: i64, b: i64) -> i64 {
    let x = a - b * 3 + a / 2 - b % 5 + a * b - 8;
    let y = x + x - a * 2 - b / 3 - x % 6 + 4;
    let z = y - x + a * 4 - b / 5 + x * 3 - 2;
    let w = z + 3 - y * x + a / 6 - b * 2 + 7;
    let v = w + z - y / 2 + x - a % 3 - b * 5 + 8;
    let u = v + 4 - w * z - y + x / 5 - a * b + 9;
    u * v * w
}

pub fn label() -> &'static str {
    "same text same text same text same text same text same text same text same text same text same text same text"
}

pub fn label_again() -> &'static str {
    "same text same text same text same text same text same text same text same text same text same text same text"
}
