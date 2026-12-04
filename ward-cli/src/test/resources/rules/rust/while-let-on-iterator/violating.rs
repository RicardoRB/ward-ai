pub fn first(v: &[i32]) -> i32 {
    let mut it = v.iter();
    let mut s = 0;
    while let Some(x) = it.next() {
        s += x;
    }
    s
}

pub fn used_after(v: &[i32]) -> i32 {
    let mut it = v.iter();
    let mut s = 0;
    while let Some(x) = it.next() {
        s += x;
    }
    s + it.count() as i32
}
