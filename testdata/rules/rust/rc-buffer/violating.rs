use std::rc::Rc;
use std::sync::Arc;

pub struct Names {
    pub text: Rc<String>,
    pub list: Arc<Vec<u32>>,
}
