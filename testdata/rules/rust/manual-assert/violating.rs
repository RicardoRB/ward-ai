fn check(a: u32, b: u32) {
    if a > b {
        panic!("a is larger than b");
    }
    if a == 0 {
        panic!("a is zero")
    }
}
