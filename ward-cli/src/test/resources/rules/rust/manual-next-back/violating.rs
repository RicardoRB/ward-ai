pub fn last<'a>(items: &'a [u32], text: &str) -> (Option<&'a u32>, Option<char>) {
    let a = items.iter().rev().next();
    let b = text.chars().rev().next();
    (a, b)
}
