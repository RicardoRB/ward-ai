mod parser;
mod printer;

pub use parser::parse;

pub struct Config {
    pub width: usize,
}

impl Config {
    pub fn new() -> Self {
        Self { width: 80 }
    }
}

fn helper() {}

const LIMIT: usize = 10;

macro_rules! local {
    () => {};
}
