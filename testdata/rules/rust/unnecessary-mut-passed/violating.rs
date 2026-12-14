fn read(value: &u32) -> u32 {
    *value
}

pub fn run() -> u32 {
    let mut n = 3;
    read(&mut n)
}
