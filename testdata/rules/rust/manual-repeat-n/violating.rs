use std::iter::repeat;

pub fn spaces(n: usize) -> String {
    repeat(' ').take(n).collect()
}

pub fn dashes(n: usize) -> String {
    std::iter::repeat('-').take(n).collect()
}
