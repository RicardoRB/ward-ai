use std::any::Any;

pub fn view(boxed: Box<dyn Any>) {
    let any: &dyn Any = &boxed;
    let _ = any;
}
