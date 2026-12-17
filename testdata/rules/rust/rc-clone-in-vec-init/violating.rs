use std::rc::Rc;
use std::sync::{Arc, Mutex};

fn shared() {
    let a = vec![Rc::new(0); 3];
    let b = vec![Arc::new(Mutex::new(0)); 3];
    let _ = (a, b);
}
