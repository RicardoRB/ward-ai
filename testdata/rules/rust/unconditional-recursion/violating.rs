pub fn forever(n: u32) -> u32 {
    forever(n + 1)
}

pub fn logged(n: u32) {
    println!("{n}");
    logged(n);
}

pub struct Counter;

impl Counter {
    pub fn count(&self) -> u32 {
        self.count()
    }

    pub fn total() -> u32 {
        Self::total()
    }
}
