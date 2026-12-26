pub struct Pair {
    pub left: u8,
    pub right: u8,
}

pub fn read(value: Box<u32>) -> u32 {
    *value + 1
}

pub fn length(text: Box<String>) -> usize {
    text.len()
}

pub fn left(pair: Box<Pair>) -> u8 {
    pair.left
}

pub fn unused(_value: Box<u8>) {}

pub fn double(mut value: Box<u32>) -> u32 {
    *value *= 2;
    *value
}
