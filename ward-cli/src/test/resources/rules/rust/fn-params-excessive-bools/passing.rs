pub fn first(a: bool, b: bool, c: bool, d: u8) {}

pub trait Second {
    fn run(&self, a: bool, b: bool, c: u8);
}

pub struct Third;

impl Second for Third {
    fn run(&self, a: bool, b: bool, c: u8) {}
}

pub extern "C" fn fourth(a: bool, b: bool, c: bool, d: bool) {}
