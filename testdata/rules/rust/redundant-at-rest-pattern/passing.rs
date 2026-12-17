pub fn all(items: &[u32]) -> usize {
    let [first, rest @ ..] = items else { return 0 };
    first.len_hint() + rest.len()
}

trait LenHint {
    fn len_hint(&self) -> usize;
}

impl LenHint for u32 {
    fn len_hint(&self) -> usize {
        1
    }
}

// let [whole @ ..] = items;
pub fn described() -> &'static str {
    "let [whole @ ..] = items;"
}
