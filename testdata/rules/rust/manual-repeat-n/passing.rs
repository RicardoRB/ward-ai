use std::iter::repeat_n;

pub fn spaces(n: usize) -> String {
    repeat_n(' ', n).collect()
}

pub fn endless() -> impl Iterator<Item = u32> {
    std::iter::repeat(1)
}

// repeat(' ').take(n)
pub fn described() -> &'static str {
    "repeat(' ').take(n)"
}
