pub struct Counter {
    pub total: u32,
}

impl Counter {
    pub fn limit(&self) -> u32 {
        100
    }

    pub fn double(&mut self, value: u32) -> u32 {
        value * 2
    }
}
