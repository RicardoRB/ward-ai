fn helper() -> u8 {
    1
}

pub fn exported() -> u8 {
    helper()
}

const LIMIT: u8 = 3;

pub fn limit() -> u8 {
    LIMIT
}

#[derive(Debug)]
struct Used;

pub fn used() -> Used {
    Used
}

fn _ignored() {}

fn main() {}

// fn commented() {}
pub const TEXT: &str = "fn quoted() {}";
