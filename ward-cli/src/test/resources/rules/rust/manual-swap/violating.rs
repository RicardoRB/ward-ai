pub fn first(mut x: i32, mut y: i32) -> (i32, i32) {
    let t = x;
    x = y;
    y = t;
    (x, y)
}
