pub fn used_in_body(v: &[i32]) -> i32 {
    let mut it = v.iter();
    let mut s = 0;
    while let Some(x) = it.next() {
        s += x;
        if s > 3 {
            it.next();
        }
    }
    s
}
