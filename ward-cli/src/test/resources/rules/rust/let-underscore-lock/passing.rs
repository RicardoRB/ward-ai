use std::sync::{Mutex, RwLock};

pub fn keeps_the_guard(m: &Mutex<i32>) -> i32 {
    let guard = m.lock().unwrap();
    *guard
}

pub fn binds_a_named_guard(m: &Mutex<i32>) {
    let _guard = m.lock();
}

pub fn reads_through_the_guard(l: &RwLock<i32>) -> i32 {
    *l.read().unwrap()
}

pub fn drops_something_else(v: &Vec<i32>) {
    let _ = v.len();
}

pub fn drops_a_plain_value(m: &Mutex<i32>) {
    let _ = m.is_poisoned();
}

pub struct Gate;

impl Gate {
    pub fn lock(&self) -> u8 {
        1
    }

    pub fn enter(&self) {
        let _ = self.lock();
    }
}
