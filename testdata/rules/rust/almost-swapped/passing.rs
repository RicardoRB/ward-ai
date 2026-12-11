pub fn flip(mut a: i32, mut b: i32) -> (i32, i32) {
    std::mem::swap(&mut a, &mut b);
    (a, b)
}

pub fn through_temporary(mut a: i32, mut b: i32) -> (i32, i32) {
    let held = a;
    a = b;
    b = held;
    (a, b)
}

pub fn copies(mut a: i32, b: i32, c: i32) -> i32 {
    a = b;
    a = c;
    a
}

pub fn separated(mut a: i32, mut b: i32) -> i32 {
    a = b;
    println!("{a}");
    b = a;
    b
}

// a = b; b = a;
pub fn described() -> &'static str {
    "a = b; b = a;"
}
