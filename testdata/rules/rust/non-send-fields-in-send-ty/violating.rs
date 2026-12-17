use std::rc::Rc;

pub struct Shared {
    items: Rc<Vec<u32>>,
}

unsafe impl Send for Shared {}

pub struct Handle {
    raw: *mut u8,
}

unsafe impl Send for Handle {}
