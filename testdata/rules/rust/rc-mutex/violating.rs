use std::rc::Rc;
use std::sync::Mutex;

pub struct Shared {
    pub inner: Rc<Mutex<u32>>,
}
