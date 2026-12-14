use std::any::Any;

pub fn view(boxed: Box<dyn Any>) {
    let any: &dyn Any = &*boxed;
    let _ = any;
}

pub fn number(n: u32) {
    let any: &dyn Any = &n;
    let _ = any;
}
