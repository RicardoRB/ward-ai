use std::sync::{Mutex, RwLock};

pub fn drops_the_lock_result(m: &Mutex<i32>) {
    let _ = m.lock();
}

pub fn drops_the_guard(m: &Mutex<i32>) {
    let _ = m.lock().unwrap();
}

pub fn drops_a_read_guard(l: &RwLock<String>) {
    let _ = l.read();
}

pub fn drops_a_write_guard(l: &RwLock<String>) {
    let _ = l.write().unwrap();
}
