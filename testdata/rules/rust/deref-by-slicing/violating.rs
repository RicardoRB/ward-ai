fn whole(text: &String) -> &str {
    &text[..]
}

fn whole_mut(items: &mut Vec<u32>) -> &mut [u32] {
    &mut items[..]
}
