use std::fmt;

#[must_use]
pub fn total(values: &[u32]) -> u32 {
    values.iter().sum()
}

pub fn fill(values: &mut Vec<u32>) -> usize {
    values.push(1);
    values.len()
}

pub fn parse(text: &str) -> Result<u32, std::num::ParseIntError> {
    text.parse()
}

pub fn nothing(values: &[u32]) {
    let _ = values;
}

fn private(values: &[u32]) -> u32 {
    values.iter().sum()
}

pub struct Counter {
    value: u32,
}

impl Counter {
    #[must_use = "the value is a copy"]
    pub fn current(&self) -> u32 {
        self.value
    }

    pub fn bump(&mut self) -> u32 {
        self.value += 1;
        self.value
    }
}

impl fmt::Display for Counter {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}", self.value)
    }
}

// pub fn total(values: &[u32]) -> u32 { 0 }
const NOTE: &str = "pub fn total(values: &[u32]) -> u32 { 0 }";

#[cfg(test)]
mod tests {
    pub fn total(values: &[u32]) -> u32 {
        values.iter().sum()
    }

    #[tokio::test]
    pub fn counts() -> usize {
        1
    }
}
