use std::sync::Mutex;

pub struct Flag {
    pub on: Mutex<bool>,
}

struct Flag {
    set: std::sync::Mutex<bool>,
}
