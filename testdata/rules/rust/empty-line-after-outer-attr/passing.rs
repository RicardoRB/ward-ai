#![allow(dead_code)]

#[derive(Debug)]
pub struct Marker;

pub struct Holder {
    #[allow(dead_code)]
    size: usize,
}

pub fn text() -> &'static str {
    // #[derive(Debug)]
    "#[derive(Debug)]"
}
