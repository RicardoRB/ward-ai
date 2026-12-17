use std::mem::transmute;

pub struct Pair(u8, u8);

pub fn pair_to_word(pair: Pair) -> u16 {
    unsafe { transmute::<Pair, u16>(pair) }
}

pub fn resized(values: Vec<u8>) -> Vec<u16> {
    unsafe { std::mem::transmute(values) }
}

pub fn tuple_to_word(parts: (u8, u8)) -> u16 {
    unsafe { transmute(parts) }
}
