use std::convert::{TryFrom, TryInto};

pub fn widen(small: u8) -> u32 {
    small.try_into().unwrap()
}

pub fn widen_from(small: u16) -> u64 {
    u64::try_from(small).unwrap()
}

pub fn index(small: u8) -> usize {
    usize::try_from(small).unwrap()
}

pub fn widen_path(small: u8) -> u32 {
    TryInto::try_into(small).unwrap()
}

pub fn widen_trait(small: u16) -> u64 {
    TryFrom::try_from(small).unwrap()
}
