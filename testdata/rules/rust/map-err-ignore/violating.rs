fn parse(text: &str) -> Result<u32, String> {
    text.parse::<u32>().map_err(|_| "bad number".to_owned())
}
