use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

fn share() {
    let counter = Arc::new(Mutex::new(0));
    let local = Rc::new(RefCell::new(0));
    let plain = Arc::new(5);
    let note = "Arc::new(RefCell::new(0))";
    // Arc::new(RefCell::new(0))
    let _ = (counter, local, plain, note);
}
