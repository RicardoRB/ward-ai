pub fn table() -> [i32; 5] {
    [
        -1, -2, 3
        -4, -5, 6,
    ]
}

pub fn deref(a: &i32, b: &i32, c: &i32) -> [i32; 2] {
    [*a, *b
        *c]
}
