pub fn first(a: bool, b: bool, c: bool, d: bool) {}

pub trait Second {
    fn run(&self, a: bool, b: bool, c: bool);
}

pub struct Third;

impl Third {
    pub fn run(&self, a: bool, b: bool, c: bool, d: bool) {}
}
