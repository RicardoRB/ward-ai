fn check(value: u32) -> Result<u32, String> {
    if value == 0 {
        panic!("zero");
    }
    assert!(value < 100);
    Ok(value)
}

fn read(value: u32) -> std::io::Result<u32> {
    unreachable!();
}
