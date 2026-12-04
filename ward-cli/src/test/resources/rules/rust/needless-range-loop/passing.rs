pub fn offset_index(v: &[i32]) -> i32 {
    let mut s = 0;
    for i in 1..v.len() {
        s += v[i - 1];
    }
    s
}

pub fn iterate(v: &[i32]) -> i32 {
    let mut s = 0;
    for x in v {
        s += x;
    }
    s
}
