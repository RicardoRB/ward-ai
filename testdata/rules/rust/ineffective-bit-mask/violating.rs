fn masks(x: u32) -> bool {
    let a = (x | 1) < 8;
    let b = (x | 3) >= 4;
    let c = (x | 7) <= 15;
    let d = (x | 1) > 7;
    a || b || c || d
}
