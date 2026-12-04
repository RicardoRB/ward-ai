pub fn last<'a>(items: &'a [u32], text: &str) -> (Option<&'a u32>, Option<char>, Option<&'a u32>) {
    let a = items.iter().next_back();
    let b = text.chars().next_back();
    let c = items.iter().rev().nth(1);
    (a, b, c)
}
