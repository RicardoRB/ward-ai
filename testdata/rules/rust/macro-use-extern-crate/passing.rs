extern crate serde;

#[macro_use]
mod helpers {}

// #[macro_use] extern crate serde;
pub fn described() -> &'static str {
    "#[macro_use] extern crate serde;"
}
