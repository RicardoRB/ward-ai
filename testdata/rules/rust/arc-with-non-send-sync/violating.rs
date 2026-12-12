use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

fn share() {
    let counter = Arc::new(RefCell::new(0));
    let flag = Arc::new(Cell::new(false));
    let nested = Arc::new(Rc::new(1));
    let _ = (counter, flag, nested);
}
