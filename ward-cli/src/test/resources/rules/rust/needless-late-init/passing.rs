pub fn initialized(c: bool) -> i32 {
    let x = if c { 1 } else { 2 };
    x
}

pub fn assigned_twice(c: bool) -> i32 {
    let mut x = 0;
    if c {
        x = 1;
    }
    x
}
