use std::cell::{Cell, RefCell};

thread_local! {
    static DEPTH: Cell<u32> = Cell::new(0);
    static LOG: RefCell<Vec<String>> = RefCell::new(Vec::new());
    static LIMIT: u32 = 8;
}
