use std::rc::Rc;
use std::sync::Arc;

pub struct Names {
    pub text: Rc<str>,
    pub list: Arc<[u32]>,
    pub boxed: Rc<Box<u32>>,
}

// text: Rc<String>
pub fn described() -> &'static str {
    "text: Rc<String>"
}
