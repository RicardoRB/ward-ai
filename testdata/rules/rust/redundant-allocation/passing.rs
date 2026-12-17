use std::rc::Rc;
use std::sync::Arc;

fn plain(value: Box<u8>) -> u8 {
    *value
}

fn shared(value: Rc<u8>) -> u8 {
    *value
}

fn dynamic(value: Rc<Box<dyn Fn()>>) {
    value();
}

fn nested(value: Box<Rc<u8>>) -> u8 {
    **value
}

fn atomic(value: Arc<String>) -> usize {
    value.len()
}

fn text() -> &'static str {
    "Rc<Box<u8>>"
}
// Rc<Box<u8>>
