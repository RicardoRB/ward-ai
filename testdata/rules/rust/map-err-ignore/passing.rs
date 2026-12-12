fn parse(text: &str) -> Result<u32, String> {
    text.parse::<u32>().map_err(|error| error.to_string())
}

fn wrap(text: &str) -> Result<u32, String> {
    text.parse::<u32>().map_err(describe)
}

fn describe(error: std::num::ParseIntError) -> String {
    error.to_string()
}

fn text() -> &'static str {
    ".map_err(|_| error)"
}
// .map_err(|_| error)
