pub fn run(flag: bool) -> u8 {
    // the counter
    let counter = 1;
    /// A helper item inside the function.
    fn helper() -> u8 {
        1
    }
    match flag {
        // the true arm
        true => 1,
        false => counter + helper(),
    }
}

// /// the counter
pub const TEXT: &str = "/// the counter";
