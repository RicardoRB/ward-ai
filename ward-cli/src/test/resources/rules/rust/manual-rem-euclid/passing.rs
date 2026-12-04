pub fn rem_euclid(x: i32) -> i32 {
    x.rem_euclid(4)
}

pub fn variable(x: i32, n: i32) -> i32 {
    ((x % n) + n) % n
}

pub fn other_literal(x: i32) -> i32 {
    ((x % 4) + 5) % 4
}
