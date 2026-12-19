enum Code {
    Low = 1,
    High = 300,
}

enum Signed {
    Down = -200,
    Up = 5,
}

pub fn narrow(code: Code) -> u8 {
    code as u8
}

pub fn narrow_signed(value: Signed) -> i8 {
    value as i8
}
