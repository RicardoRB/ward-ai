fn compare(a: i32, b: i32) -> bool {
    let c = a + -b;
    let d = a - -b;
    let e = a +-b;
    a < -5 || c > d || e > 0
}

// a <- 5 in a comment
const NOTE: &str = "a <- 5";
