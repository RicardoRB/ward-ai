pub fn run() -> i32 {
    'outer: loop {
        break 'outer loop { break 5 };
    }
}
