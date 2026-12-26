use std::sync::RwLock;

pub fn length(lock: &RwLock<Vec<u32>>) -> usize {
    let guard = lock.write().unwrap();
    guard.len()
}

pub fn first(lock: &RwLock<Vec<u32>>) -> Option<u32> {
    let guard = lock.write().expect("poisoned");
    let found = guard.first().copied();
    found
}
