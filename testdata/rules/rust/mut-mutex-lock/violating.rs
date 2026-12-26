use std::sync::Mutex;

pub fn bump(counter: &mut Mutex<u32>) {
    *counter.lock().unwrap() += 1;
}

pub fn read(counter: &mut Mutex<u32>) -> u32 {
    let guard = counter.lock().unwrap();
    *guard
}

pub fn boxed(counter: &mut Box<Mutex<u32>>) {
    *counter.lock().unwrap() += 1;
}
