use std::sync::Mutex;
use std::sync::atomic::AtomicU64;

pub struct Counter {
    pub n: AtomicU64,
    pub names: Mutex<Vec<String>>,
}

// n: Mutex<u64>
pub fn described() -> &'static str {
    "n: Mutex<u64>"
}
