use std::sync::{Condvar, Mutex};

pub struct Gate {
    pub state: Mutex<usize>,
    pub ready: Condvar,
}
