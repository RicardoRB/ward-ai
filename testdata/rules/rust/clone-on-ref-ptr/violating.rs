use std::rc::Rc;
use std::sync::Arc;

fn share() {
    let shared = Rc::new(5);
    let again = shared.clone();
}

fn share_atomic() {
    let mut atomic = Arc::new(6);
    let other = atomic.clone();
}
