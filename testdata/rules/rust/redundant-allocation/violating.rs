use std::rc::Rc;
use std::sync::Arc;

fn borrowed(value: Box<&u8>) -> u8 {
    **value
}

fn shared(value: Rc<Box<u8>>) -> u8 {
    **value
}

fn atomic(value: Arc<Arc<u8>>) -> u8 {
    **value
}

fn ref_rc(value: Rc<&str>) -> usize {
    value.len()
}
