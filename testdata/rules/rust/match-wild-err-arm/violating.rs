pub fn read(value: Result<u32, String>) -> u32 {
    match value {
        Ok(v) => v,
        Err(_) => panic!("no value"),
    }
}

pub fn read_block(value: Result<u32, String>) -> u32 {
    match value {
        Ok(v) => v,
        Err(_) => {
            unreachable!()
        }
    }
}
