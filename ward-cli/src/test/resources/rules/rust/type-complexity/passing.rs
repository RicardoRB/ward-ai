pub fn first(x: Vec<Vec<Vec<Vec<Vec<u8>>>>>) {}

pub type Alias = Vec<Vec<Vec<Vec<Vec<Vec<Vec<Vec<Vec<u8>>>>>>>>>;

pub fn second(x: Alias) {}

pub struct Third;

pub trait Source {
    fn run(&self, x: Alias);
}

impl Source for Third {
    fn run(&self, x: Vec<Vec<Vec<Vec<Vec<Vec<Vec<Vec<Vec<u8>>>>>>>>>) {}
}

pub fn fourth(x: &str, y: &[u8], z: *const u8, w: fn(u8) -> u8) {}

pub fn fifth(x: Option<Result<Vec<String>, std::io::Error>>) {}
