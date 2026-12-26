use std::fmt::Write;
use std::io::{BufRead, Read};

pub fn render() -> String {
    let mut out = String::new();
    let _ = write!(out, "hello");
    out
}

pub fn lines(input: &[u8]) -> usize {
    let mut count = 0;
    for line in input.lines() {
        let _ = line;
        count += 1;
    }
    count
}

pub fn bytes(mut input: &[u8]) -> usize {
    let mut buffer = Vec::new();
    input.read_to_end(&mut buffer).unwrap_or(0)
}

mod inner;
use std::ops::Neg;

pub fn negated(value: i32) -> i32 {
    value.neg()
}
