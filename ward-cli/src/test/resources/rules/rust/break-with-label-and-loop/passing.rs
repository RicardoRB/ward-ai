pub fn run() -> i32 {
    let mut count = 0;
    'outer: loop {
        count += 1;
        if count > 2 {
            break 'outer;
        }
    }
    count
}

pub fn value() -> i32 {
    'outer: loop {
        break 'outer 5;
    }
}
