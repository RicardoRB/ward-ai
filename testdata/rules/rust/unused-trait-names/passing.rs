use std::fmt::Write as _;
use std::io::{BufRead as _, Read};
use std::fmt::Display;
use std::hash::Hash;

pub fn render() -> String {
    let mut out = String::new();
    let _ = write!(out, "hello");
    out
}

pub fn lines(input: &[u8]) -> usize {
    input.lines().count()
}

pub fn named<T: Display>(value: T) -> String {
    format!("{value}")
}

pub fn path_call(mut input: &[u8]) -> usize {
    let mut buffer = Vec::new();
    Read::read_to_end(&mut input, &mut buffer).unwrap_or(0)
}

pub fn hashed<T: Hash>(value: &T) -> u64 {
    use std::hash::Hasher as _;
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

mod shared;
use std::ops::Not;

pub fn flipped(flag: bool) -> bool {
    flag.not()
}
