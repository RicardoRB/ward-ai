pub fn ok() -> [i32; 6] {
    [-1, -2, 3, -4, -5, 6]
}

pub fn spaced(a: i32, b: i32) -> [i32; 2] {
    [
        a
            - b,
        a
            * b,
    ]
}

pub fn one_line(a: i32) -> [i32; 3] {
    [1 - 2, 3 * 4, a -1]
}

pub fn in_macro() -> Vec<i32> {
    vec![1, 2
        -3]
}
