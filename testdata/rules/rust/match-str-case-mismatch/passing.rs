fn parse(text: &str) -> u8 {
    let label = "Yes";
    // "Yes" => 1
    match text.to_lowercase().as_str() {
        "yes" => 1,
        _ => label.len() as u8,
    }
}

fn shout(text: &str) -> u8 {
    match text.to_uppercase().as_str() {
        "NO" => 1,
        _ => 0,
    }
}
