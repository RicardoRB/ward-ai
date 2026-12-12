fn bounds(x: u32, y: u32) -> bool {
    let a = x > 1 && x < 10;
    let b = x > 1 && y > 2;
    let c = x > 1 && x > 1;
    let d = x == 1 || x == 2;
    let e = (x > 1 && y > 0) || x > 2;
    a || b || c || d || e
}

// x > 1 && x > 2 in a comment
const NOTE: &str = "x > 1 && x > 2";
