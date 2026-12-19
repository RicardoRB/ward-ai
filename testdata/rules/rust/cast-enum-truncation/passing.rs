enum Small {
    A = 1,
    B = 255,
}

enum Wide {
    A = 1,
    B = 300,
}

enum Negative {
    A = -128,
    B = 5,
}

pub fn fits(value: Small) -> u8 {
    value as u8
}

pub fn wider(value: Wide) -> u16 {
    value as u16
}

pub fn widest(value: Wide) -> u64 {
    value as u64
}

pub fn fits_signed(value: Negative) -> i8 {
    value as i8
}

pub fn plain_integer(count: u32) -> u8 {
    count as u8
}
