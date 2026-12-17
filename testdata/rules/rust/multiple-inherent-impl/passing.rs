pub struct Counter;
pub struct Other;

impl Counter {}
impl Other {}

impl Default for Counter {
    fn default() -> Self {
        Counter
    }
}

impl Clone for Counter {
    fn clone(&self) -> Self {
        Counter
    }
}

#[cfg(unix)]
impl Counter {
    pub fn unix(&self) {}
}

#[cfg(windows)]
impl Counter {
    pub fn windows(&self) {}
}

mod inner {
    pub struct Counter;
    impl Counter {}
}

// impl Counter {}
pub const TEXT: &str = "impl Counter {}";
