fn masks(x: u32, y: u32) -> bool {
    let a = (x & 3) == 2;
    let b = (x | 1) == 3;
    let c = (x & 7) < 5;
    let d = (x & 0xff) == y;
    let e = (x & 7) == 7;
    a || b || c || d || e
}

// (x & 1) == 2 in a comment
const NOTE: &str = "(x & 1) == 2";
