use std::cell::{Cell, RefCell};

thread_local! {
    static DEPTH: Cell<u32> = const { Cell::new(0) };
    static LOG: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

struct Counter(u32);
impl Counter {
    fn new() -> Self {
        Counter(Cell::new(0).get())
    }
}

// static DEPTH: Cell<u32> = Cell::new(0); in a comment
const NOTE: &str = "static DEPTH: Cell<u32> = Cell::new(0);";
