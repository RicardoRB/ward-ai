struct Counter {
    value: u32,
}

impl Counter {
    fn next(&mut self) -> Option<u32> {
        self.value += 1;
        Some(self.value)
    }

    pub fn add(&self, other: &Counter) -> u32 {
        self.value + other.value
    }

    pub fn next_with<T>(&mut self, extra: T) -> Option<T> {
        Some(extra)
    }

    pub fn from_str<T>(text: &str) -> Option<T> {
        let _ = text;
        None
    }
}

impl Iterator for Counter {
    type Item = u32;

    fn next(&mut self) -> Option<u32> {
        self.value += 1;
        Some(self.value)
    }
}

fn text() -> &'static str {
    // pub fn next(&mut self) -> Option<u32>
    "pub fn next(&mut self) -> Option<u32>"
}

pub struct Shared {
    value: std::sync::RwLock<u32>,
}

impl Shared {
    pub fn borrow(&self) -> std::sync::RwLockReadGuard<'_, u32> {
        self.value.read().unwrap()
    }
}
