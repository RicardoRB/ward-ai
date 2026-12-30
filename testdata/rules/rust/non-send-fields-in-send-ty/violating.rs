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

struct Owned<T> {
    first: *mut T,
    all: Vec<T>,
}

unsafe impl<T> Send for Owned<T> {}

struct Counted {
    counts: *mut Vec<std::rc::Rc<u8>>,
}

unsafe impl Send for Counted {}
