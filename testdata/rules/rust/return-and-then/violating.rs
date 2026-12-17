fn next_even(value: Option<u32>) -> Option<u32> {
    value.and_then(|v| if v % 2 == 0 { Some(v) } else { None })
}

fn parse_doubled(text: Result<String, String>) -> Result<u32, String> {
    text.and_then(|t| t.parse::<u32>().map_err(|e| e.to_string()))
}
