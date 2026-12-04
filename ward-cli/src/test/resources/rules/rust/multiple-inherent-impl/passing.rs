pub struct First;

impl First {
    pub fn a(&self) {}
}

pub trait Marker {}

impl Marker for First {}

pub struct Second<T>(T);

impl Second<u8> {
    pub fn a(&self) {}
}

impl Second<u16> {
    pub fn a(&self) {}
}
