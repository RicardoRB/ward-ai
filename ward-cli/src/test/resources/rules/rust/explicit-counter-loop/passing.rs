pub fn used_after(v: &[i32]) -> i32 {
    let mut i = 0;
    let mut s = 0;
    for x in v {
        s += x * i;
        i += 1;
    }
    s + i
}

pub fn conditional(v: &[i32]) -> i32 {
    let mut i = 0;
    let mut s = 0;
    for x in v {
        if *x > 1 {
            i += 1;
        }
        s += x * i;
    }
    s
}

pub fn enumerate(v: &[i32]) -> i32 {
    let mut s = 0;
    for (i, x) in v.iter().enumerate() {
        s += x * i as i32;
    }
    s
}
