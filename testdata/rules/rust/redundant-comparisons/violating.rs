fn bounds(x: u32, y: u32) -> bool {
    let a = x > 1 && x > 2;
    let b = y < 10 || y <= 20;
    let c = x >= 5 && y > 1 && x > 3;
    a || b || c
}
