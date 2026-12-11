use std::sync::Mutex;
use std::sync::atomic::AtomicBool;

pub struct Flag {
    pub on: AtomicBool,
    pub name: Mutex<String>,
}

// on: Mutex<bool>
pub fn described() -> &'static str {
    "on: Mutex<bool>"
}
