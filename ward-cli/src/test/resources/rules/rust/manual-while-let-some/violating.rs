pub fn first(mut v: Vec<i32>) -> i32 {
    let mut s = 0;
    while !v.is_empty() {
        let x = v.pop().unwrap();
        s += x;
    }
    s
}
