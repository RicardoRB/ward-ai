fn view(text: String, mut count: u32) -> usize {
    let text = &text;
    let count = &mut count;
    text.len() + *count as usize
}
