pub fn total(values: &[u32]) -> u32 {
    values.iter().sum()
}

pub struct Counter {
    value: u32,
}

impl Counter {
    pub fn current(&self) -> u32 {
        self.value
    }

    pub fn doubled(&self) -> Option<u32> {
        self.value.checked_mul(2)
    }
}

pub struct Plain;

pub fn plain() -> Plain {
    Plain
}
