pub fn find() -> u32 {
    'outer: loop {
        let inner = loop {
            break 1;
        };
        break 'outer;
    }
}

// break 'a loop { break; }
pub fn described() -> &'static str {
    "break 'a loop { break; }"
}
