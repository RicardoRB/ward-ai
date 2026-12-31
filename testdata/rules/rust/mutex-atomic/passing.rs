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

struct Gate {
    open: std::sync::Mutex<bool>,
    changed: std::sync::Condvar,
}

fn waits(pair: &(Mutex<bool>, Condvar)) {}
