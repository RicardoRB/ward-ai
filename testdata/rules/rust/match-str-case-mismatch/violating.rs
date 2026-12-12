fn parse(text: &str) -> u8 {
    match text.to_lowercase().as_str() {
        "Yes" => 1,
        _ => 0,
    }
}

fn shout(text: &str) -> u8 {
    match text.to_uppercase().as_str() {
        "no" => 1,
        _ => 0,
    }
}
