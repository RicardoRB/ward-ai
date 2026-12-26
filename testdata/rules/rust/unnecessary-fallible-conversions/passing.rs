use std::convert::{TryFrom, TryInto};

pub fn narrow(big: u64) -> u32 {
    big.try_into().unwrap()
}

pub fn narrow_from(big: i32) -> u8 {
    u8::try_from(big).unwrap()
}

pub fn index(wide: u32) -> usize {
    usize::try_from(wide).unwrap()
}

pub fn sign(value: i32) -> u32 {
    value.try_into().unwrap()
}

pub struct Even(u32);

impl TryFrom<u32> for Even {
    type Error = std::convert::Infallible;

    fn try_from(value: u32) -> Result<Self, Self::Error> {
        Ok(Even(value))
    }
}

pub fn make(value: u32) -> Even {
    Even::try_from(value).unwrap()
}

pub fn infallible(small: u8) -> u32 {
    small.into()
}

pub fn unknown(value: Missing) -> u32 {
    value.try_into().unwrap()
}

pub fn narrow_path(big: u64) -> u32 {
    TryInto::try_into(big).unwrap()
}

pub fn narrow_trait(big: i64) -> u8 {
    TryFrom::try_from(big).unwrap()
}

pub fn unknown_path(value: Missing) -> u32 {
    TryInto::try_into(value).unwrap()
}
