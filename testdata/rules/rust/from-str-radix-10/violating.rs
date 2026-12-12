fn parse(text: &str) -> Result<u32, std::num::ParseIntError> {
    u32::from_str_radix(text, 10)
}

fn parse_signed(text: &str) -> Result<i64, std::num::ParseIntError> {
    i64::from_str_radix(text, 10)
}
