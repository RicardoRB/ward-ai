pub fn first(v: &[i32]) -> i32 {
    let mut i = 0;
    let mut s = 0;
    for x in v {
        s += x * i;
        i += 1;
    }
    s
}
