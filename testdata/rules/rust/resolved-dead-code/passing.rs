mod child;

fn shared() -> u8 {
    3
}

const LIMIT: u8 = 4;

struct Holder(u8);

#[allow(dead_code)]
fn kept_on_purpose() {}

pub fn run() -> u8 {
    let holder = Holder(LIMIT);
    child::go() + holder.0
}

fn main() {}
