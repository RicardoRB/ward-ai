fn answer() -> i32 {
    42
}

pub fn compares_numbers() -> bool {
    answer() == answer()
}

pub fn compares_text(a: &str, b: &str) -> bool {
    a == b
}

pub fn compares_options(a: Option<()>, b: Option<()>) -> bool {
    a == b
}

pub trait Probe {
    fn probe(&self) -> u8;
}

pub fn unknown_operands<T: Probe>(t: T) -> bool {
    t.probe() == t.probe()
}

pub fn ordered(a: u8, b: u8) -> bool {
    a < b
}
