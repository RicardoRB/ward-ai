use std::rc::Rc;

#[derive(Clone)]
pub struct Owner {
    pub name: String,
}

pub struct Odd;

impl Odd {
    pub fn clone(&self) -> u8 {
        1
    }
}

pub fn copies(owner: &Owner, name: &String, shared: &Rc<u8>, odd: &Odd) -> (Owner, String, Rc<u8>, u8) {
    (owner.clone(), name.clone(), shared.clone(), odd.clone())
}

pub fn generic<T: Clone>(value: &T) -> T {
    value.clone()
}

pub fn plain(n: u32) -> u32 {
    n
}
