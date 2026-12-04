pub fn real(v: &[i32]) -> i32 {
    let mut s = 0;
    for x in v {
        s += *x;
    }
    s
}

pub fn retry(n: i32) -> i32 {
    loop {
        match n {
            1 => return 1,
            _ => continue,
        }
    }
}

pub fn conditional(mut n: i32) -> i32 {
    loop {
        if n > 3 {
            break;
        }
        n += 1;
    }
    n
}

pub fn half(mut n: i32) -> i32 {
    loop {
        if n == 1 {
            return 1;
        } else {
            n += 1;
        }
    }
}

pub fn some_arms(n: i32) -> i32 {
    loop {
        match n {
            1 => return 1,
            _ => {}
        }
    }
}

pub fn panics() {
    loop {
        panic!("never");
    }
}

pub fn skip(v: &[i32]) -> i32 {
    for x in v {
        if *x < 0 {
            continue;
        }
        return *x;
    }
    0
}

pub fn nested(v: &[i32]) {
    loop {
        for x in v {
            if *x > 1 {
                break;
            }
        }
    }
}
