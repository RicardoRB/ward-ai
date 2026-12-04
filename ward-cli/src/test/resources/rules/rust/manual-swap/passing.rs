pub fn not_a_swap(mut x: i32, mut y: i32) -> (i32, i32) {
    let t = x;
    x = y;
    y = t + 1;
    (x, y)
}
