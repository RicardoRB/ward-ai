use std::sync::Mutex;

pub struct Flag {
    pub on: Mutex<bool>,
}
