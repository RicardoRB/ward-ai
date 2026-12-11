use std::rc::Rc;
use std::cell::RefCell;
use std::sync::{Arc, Mutex};

pub struct Shared {
    pub cell: Rc<RefCell<u32>>,
    pub inner: Arc<Mutex<u32>>,
}

// inner: Rc<Mutex<u32>>
pub fn described() -> &'static str {
    "inner: Rc<Mutex<u32>>"
}
