pub fn total(values: &[u32]) -> u32 {
    values.iter().sum()
}

pub struct Counter {
    value: u32,
}

impl Counter {
    pub fn current(&self) -> u32 {
        self.value
    }

    pub fn doubled(&self) -> Option<u32> {
        self.value.checked_mul(2)
    }
}

pub struct Plain;

pub fn plain() -> Plain {
    Plain
}

mod inner {
    #[must_use]
    pub struct Token;
}

pub struct Token;

pub fn outer_token(n: u8) -> Token {
    Token
}
