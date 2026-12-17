fn first_big(items: &[u32]) -> Option<&u32> {
    items.iter().skip_while(|x| **x < 10).next()
}

fn first_word(text: &str) -> Option<char> {
    text.chars().skip_while(|c| c.is_whitespace()).next()
}
