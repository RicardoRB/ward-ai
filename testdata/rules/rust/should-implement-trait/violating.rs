struct Counter {
    value: u32,
}

impl Counter {
    pub fn next(&mut self) -> Option<u32> {
        self.value += 1;
        Some(self.value)
    }

    pub fn add(self, other: Counter) -> Counter {
        Counter { value: self.value + other.value }
    }

    pub fn default() -> Counter {
        Counter { value: 0 }
    }

    pub fn from_str(text: &str) -> Counter {
        Counter { value: text.len() as u32 }
    }

    pub fn clone(&self) -> Counter {
        Counter { value: self.value }
    }
}
