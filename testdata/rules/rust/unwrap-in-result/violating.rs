fn parse(text: &str) -> Result<u32, String> {
    let value = text.parse::<u32>().unwrap();
    Ok(value)
}

fn first(items: &[u32]) -> Option<u32> {
    let head = items.first().expect("not empty");
    Some(*head)
}
