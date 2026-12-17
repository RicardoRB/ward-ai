mod parser;
mod printer;

pub use parser::parse;
use std::fmt;

extern crate alloc;

#[macro_export]
macro_rules! shared {
    () => {};
}

#[cfg(test)]
mod tests {
    fn helper() {}
}

mod inline {
    pub struct Part;
}
