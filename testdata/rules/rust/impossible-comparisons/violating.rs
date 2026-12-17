fn check(x: i32, limit: i32) -> bool {
    let a = x > 5 && x < 5;
    let b = x >= limit && x < limit;
    let c = x == 3 && x != 3;
    a || b || c
}
