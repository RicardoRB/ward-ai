pub fn first(v: &[i32]) -> i32 {
    for x in v {
        return *x;
    }
    0
}

pub fn once(n: i32) {
    loop {
        log(n);
        break;
    }
}

pub fn either(n: i32) -> i32 {
    while n > 0 {
        if n == 1 {
            return 1;
        } else {
            return 2;
        }
    }
    0
}

pub fn arms(n: i32) -> i32 {
    'outer: loop {
        match n {
            1 => return 1,
            _ => break 'outer,
        }
    }
    0
}

pub fn first_item(it: &mut impl Iterator<Item = i32>) -> Option<i32> {
    while let Some(x) = it.next() {
        return Some(x);
    }
    None
}
