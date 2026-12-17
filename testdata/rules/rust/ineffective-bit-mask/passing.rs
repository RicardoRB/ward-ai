fn masks(x: u32) -> bool {
    let a = (x | 8) < 8;
    let b = (x | 1) < 6;
    let c = (x | 1) == 8;
    let d = (x | 9) > 7;
    let e = (x & 1) < 8;
    a || b || c || d || e
}

// (x | 1) < 8 in a comment
const NOTE: &str = "(x | 1) < 8";
