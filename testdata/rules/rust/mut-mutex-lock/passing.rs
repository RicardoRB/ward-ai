use std::sync::{Arc, Mutex};

pub fn shared(counter: &Mutex<u32>) {
    *counter.lock().unwrap() += 1;
}

pub fn owned() -> u32 {
    let counter = Mutex::new(1);
    let guard = counter.lock().unwrap();
    *guard
}

pub fn through_arc(counter: &mut Arc<Mutex<u32>>) {
    *counter.lock().unwrap() += 1;
}

pub fn exclusive(counter: &mut Mutex<u32>) {
    *counter.get_mut().unwrap() += 1;
}

pub struct Door;

impl Door {
    pub fn lock(&mut self) {}
}

pub fn close(door: &mut Door) {
    door.lock();
}

pub fn unknown(gate: &mut Gate) {
    gate.lock();
}

pub fn boxed_shared(counter: &Box<Mutex<u32>>) {
    *counter.lock().unwrap() += 1;
}

pub fn boxed_owned(counter: Box<Mutex<u32>>) {
    *counter.lock().unwrap() += 1;
}

pub fn boxed_exclusive(counter: &mut Box<Mutex<u32>>) {
    *counter.get_mut().unwrap() += 1;
}

pub fn boxed_arc(counter: &mut Box<Arc<Mutex<u32>>>) {
    *counter.lock().unwrap() += 1;
}
