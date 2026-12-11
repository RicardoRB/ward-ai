pub fn factorial(n: u32) -> u32 {
    if n == 0 {
        return 1;
    }
    n * factorial(n - 1)
}

pub fn countdown(n: u32) {
    if n > 0 {
        countdown(n - 1);
    }
}

pub fn other() {
    helper();
}

fn helper() {}

pub struct Counter;

impl Counter {
    pub fn count(&self) -> u32 {
        count()
    }
}

// forever(1)
pub const TEXT: &str = "forever(1)";
