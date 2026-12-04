pub fn first(x: Vec<Vec<Vec<Vec<Vec<Vec<u8>>>>>>) {}

pub struct Second {
    field: Vec<Vec<Vec<Vec<Vec<Vec<u8>>>>>>,
}

pub static THIRD: Option<Vec<Vec<Vec<Vec<Vec<u8>>>>>> = None;

pub fn fourth() -> Vec<Vec<Vec<Vec<Vec<Vec<u8>>>>>> {
    Vec::new()
}

pub fn fifth() {
    let _x: Vec<Vec<Vec<Vec<Vec<Vec<u8>>>>>> = Vec::new();
}

pub trait Sixth {
    fn run(&self, x: Vec<Vec<Vec<Vec<Vec<Vec<u8>>>>>>);
}

pub fn seventh(x: Box<dyn Fn(Vec<Vec<Vec<Vec<u8>>>>) -> Vec<Vec<Vec<Vec<u8>>>>>) {}
