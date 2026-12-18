mod child;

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

// Used only by the module in the other file.
fn shared() -> u8 {
    3
}

#[allow(dead_code)]
fn kept_on_purpose() {}

pub fn run() -> u8 {
    child::go()
}

#[cfg_attr(not(feature = "full"), allow(dead_code))]
fn kept_in_some_builds() {}

mod other_builds {
    #![cfg_attr(all(unix, not(loom)), expect(dead_code, reason = "used by other builds"))]
    fn helper() {}
}
