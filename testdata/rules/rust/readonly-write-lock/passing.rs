use std::sync::RwLock;

pub fn push(lock: &RwLock<Vec<u32>>) {
    let mut guard = lock.write().unwrap();
    guard.push(1);
}

pub fn read(lock: &RwLock<Vec<u32>>) -> usize {
    let guard = lock.read().unwrap();
    guard.len()
}

pub fn mixed(lock: &RwLock<Vec<u32>>) -> usize {
    let mut guard = lock.write().unwrap();
    let before = guard.len();
    guard.clear();
    before
}

pub fn dereferenced(lock: &RwLock<u32>) -> u32 {
    let guard = lock.write().unwrap();
    *guard
}

pub fn handed_on(lock: &RwLock<Vec<u32>>) {
    let guard = lock.write().unwrap();
    drop(guard);
}
