pub fn while_let(mut v: Vec<i32>) -> i32 {
    let mut s = 0;
    while let Some(x) = v.pop() {
        s += x;
    }
    s
}

pub fn other_first(mut v: Vec<i32>) -> i32 {
    let mut s = 0;
    while !v.is_empty() {
        s += 1;
        let x = v.pop().unwrap();
        s += x;
    }
    s
}
