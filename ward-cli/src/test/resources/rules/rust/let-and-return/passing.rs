fn compute() -> i32 {
    1
}

pub fn used_again() -> i32 {
    let x = compute();
    x + 1
}

pub fn other_name() -> i32 {
    let x = compute();
    x + 0
}
