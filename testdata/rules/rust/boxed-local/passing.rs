use std::fmt::Debug;

pub trait Take {
    fn take(&self, value: Box<u32>) -> u32;
}

pub struct Holder;

impl Take for Holder {
    fn take(&self, value: Box<u32>) -> u32 {
        *value
    }
}

pub fn keep(value: Box<u32>) -> Box<u32> {
    value
}

pub fn store(value: Box<u32>) -> Box<u32> {
    let kept = value;
    kept
}

pub fn borrow_whole(value: Box<u32>) -> usize {
    std::mem::size_of_val(&value)
}

pub fn pass(value: Box<u32>) -> Box<u32> {
    consume(value)
}

fn consume(value: Box<u32>) -> Box<u32> {
    value
}

pub fn dynamic(value: Box<dyn Debug>) -> String {
    format!("{:?}", value)
}

pub fn slice(value: Box<[u8]>) -> usize {
    value.len()
}

pub fn big(value: Box<[u8; 1024]>) -> u8 {
    value.iter().copied().max().unwrap_or(0)
}

pub fn captured(value: Box<u32>) -> impl Fn() -> u32 {
    move || *value
}

pub fn reset(mut value: Box<u32>) -> u32 {
    value = Box::new(1);
    *value
}

pub fn shadow(value: Box<u32>) -> u32 {
    let value = value;
    *value
}

pub fn shown(value: Box<u32>) {
    println!("{}", value);
}

pub fn generic<T>(value: Box<T>) -> T {
    *value
}

pub fn reference(value: &Box<u32>) -> u32 {
    **value
}

pub extern "C" fn extern_c(value: Box<u32>) -> u32 {
    *value
}

mod own {
    pub struct Box<T>(pub T);

    pub fn read(value: Box<u32>) -> u32 {
        value.0
    }
}
