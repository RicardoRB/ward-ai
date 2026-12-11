use std::sync::Mutex;

pub struct Counter {
    pub n: Mutex<u64>,
}
