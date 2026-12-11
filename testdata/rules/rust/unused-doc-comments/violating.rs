pub fn run(flag: bool) -> u8 {
    /// the counter
    let counter = 1;
    match flag {
        /// the true arm
        true => 1,
        false => counter,
    }
}

pub fn tail() -> u8 {
    /// the value
    1
}
