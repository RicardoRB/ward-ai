use std::rc::Rc;

pub struct Shared {
    items: Rc<Vec<u32>>,
}

unsafe impl Send for Shared {}

pub struct Pool {
    raw: *mut u8,
    shared: Rc<*const u8>,
}

unsafe impl Send for Pool {}
