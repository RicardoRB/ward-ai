pub fn constant() -> i32 {
    7 % 3
}

pub fn euclid(index: i32, len: i32) -> i32 {
    index.rem_euclid(len)
}

pub fn text() -> &'static str {
    // index % len
    "index % len"
}

pub fn divides(a: i32, b: i32) -> bool {
    a % b == 0 || 0 != a % b
}
