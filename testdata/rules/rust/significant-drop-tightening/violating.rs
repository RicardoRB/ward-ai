use std::sync::Mutex;

pub fn bump(counter: &Mutex<u32>) -> u32 {
    let mut guard = counter.lock().unwrap();
    *guard += 1;
    let result = compute();
    log(result);
    result
}
