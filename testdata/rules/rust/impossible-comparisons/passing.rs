fn check(x: i32, y: i32, limit: i32) -> bool {
    let a = x > 5 && x < 9;
    let b = x >= limit && y < limit;
    let c = x == 3 || x != 3;
    let text = "x > 5 && x < 5";
    // x > 5 && x < 5
    a || b || c || text.is_empty()
}
