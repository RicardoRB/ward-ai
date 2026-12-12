fn parse(text: &str) -> Result<u32, std::num::ParseIntError> {
    text.parse::<u32>()
}

fn hex(text: &str) -> Result<u32, std::num::ParseIntError> {
    u32::from_str_radix(text, 16)
}

fn dynamic(text: &str, radix: u32) -> Result<u32, std::num::ParseIntError> {
    u32::from_str_radix(text, radix)
}

fn text() -> &'static str {
    "u32::from_str_radix(s, 10)"
}
// u32::from_str_radix(s, 10)
