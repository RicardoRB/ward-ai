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

struct Bounded<T> {
    first: *mut T,
    all: Vec<T>,
}

unsafe impl<T: Send> Send for Bounded<T> {}

struct Pointers<T> {
    first: *mut T,
    marker: std::marker::PhantomData<T>,
}

unsafe impl<T> Send for Pointers<T> {}

struct Cloned<T> {
    value: T,
}

unsafe impl<T: Clone> Send for Cloned<T> {}

struct Narrowed<T> {
    value: T,
}

unsafe impl<T> Send for Narrowed<T> where Vec<T>: Send {}

struct Callbacks<T> {
    one: fn(T),
    other: Box<dyn Fn(T) + Send>,
}

unsafe impl<T> Send for Callbacks<T> {}

struct Bucket<T> {
    slot: *mut T,
}

struct Buckets<T> {
    data: Bucket<T>,
}

unsafe impl<T> Send for Buckets<T> {}
