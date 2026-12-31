pub fn has(o: Option<i32>) -> bool {
    o.is_some()
}

// if let Some(_) = o {
pub const WARD_1032_IN_A_STRING: &str = r##"if let Some(_) = o {"##;

pub fn holds_the_guard(lock: &std::sync::Mutex<u8>, cell: &std::cell::RefCell<Vec<u8>>) {
    if let Ok(_) = lock.lock() {
        work();
    }
    while let Some(_) = cell.borrow_mut().pop() {
        work();
    }
}

fn held(lock: &Mutex<u8>) {
    if let Ok(_) = lock.lock() {
        work();
    }
    if let Some(_) = lock.try_lock() {
        work();
    }
}
