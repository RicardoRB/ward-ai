use std::sync::Mutex;

pub fn bump(counter: &Mutex<u32>) -> u32 {
    let mut guard = counter.lock().unwrap();
    *guard += 1;
    *guard
}

pub fn held(counter: &Mutex<u32>) {
    let _hold = counter.lock().unwrap();
    work();
}

pub fn named(counter: &Mutex<u32>) {
    let guard = counter.lock().unwrap();
    println!("{guard}");
}

pub fn other(counter: &Mutex<u32>, plain: &Plain) {
    let guard = plain.lock().unwrap();
    let _ = guard;
    work();
}
