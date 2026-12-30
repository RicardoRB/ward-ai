use std::sync::Arc;

pub struct Shared {
    items: Arc<Vec<u32>>,
    text: String,
}

unsafe impl Send for Shared {}

pub struct Handle {
    raw: *mut u8,
}

pub struct Local {
    items: std::rc::Rc<u32>,
}

pub fn text() -> &'static str {
    // unsafe impl Send for Local {}
    "unsafe impl Send for Local {}"
}

pub struct Table {
    entries: Vec<*const u8>,
    head: Option<*mut u8>,
}

unsafe impl Send for Table {}

pub struct Handle {
    raw: *mut u8,
}

unsafe impl Send for Handle {}
