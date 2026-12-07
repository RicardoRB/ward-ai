#![doc = include_str!("../README.md")]
#![allow(dead_code)]

#[doc = include_str!("notes.md")]
struct Documented;

const LIMIT: u64 = 8;

struct Wrapper(u8);

impl Wrapper {
    const LOW: u8 = 1;
    const HIGH: u8 = 9;
}

fn classify(n: u64) -> u8 {
    const KB: u64 = 1024;
    match n {
        0..LIMIT => 0,
        LIMIT..=KB => 1,
        ..=9 => 2,
        ..20 => 3,
        _ => 4,
    }
}

fn bounds(w: u8, v: i32) -> u8 {
    match w {
        Wrapper::LOW..=Wrapper::HIGH => 1,
        10.. => 2,
        _ => 0,
    };
    match v {
        i32::MIN..=0 => 1,
        1..i32::MAX => 2,
        _ => 3,
    }
}

fn nested(t: (u8, char)) -> bool {
    matches!(t, (..=3, 'a'..='z'))
}
