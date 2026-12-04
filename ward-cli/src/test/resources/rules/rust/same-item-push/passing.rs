pub fn changing(n: i32) -> Vec<i32> {
    let mut v = Vec::new();
    for i in 0..n {
        v.push(i);
    }
    v
}

pub fn two_pushes() -> Vec<i32> {
    let mut v = Vec::new();
    for i in 0..5 {
        v.push(i);
        v.push(2);
    }
    v
}
