pub struct Counter {
    pub total: u32,
}

impl Counter {
    pub fn add(&mut self, value: u32) {
        self.total += value;
    }

    pub fn new() -> Self {
        Self { total: 0 }
    }

    pub fn show(&self) -> String {
        format!("{}", self.total)
    }

    pub fn later(&self) {
        todo!()
    }
}

pub trait Limit {
    fn limit(&self) -> u32;
    fn fixed(&self) -> u32 {
        1
    }
}

impl Limit for Counter {
    fn limit(&self) -> u32 {
        100
    }
}

pub fn text() -> &'static str {
    // fn f(&self) -> u32 { 1 }
    "fn f(&self) -> u32 { 1 }"
}
