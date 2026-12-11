pub fn find() -> u32 {
    'outer: loop {
        let v = break 'outer loop {
            break 1;
        };
    }
}
