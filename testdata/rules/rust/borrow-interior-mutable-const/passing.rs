use std::cell::Cell;
use std::sync::atomic::{AtomicUsize, Ordering};

static COUNTER: AtomicUsize = AtomicUsize::new(0);
const LIMIT: usize = 3;
const SLOT: Cell<u8> = Cell::new(0);

fn bump() -> usize {
    COUNTER.fetch_add(1, Ordering::SeqCst);
    let limit = &LIMIT;
    let own = SLOT;
    own.set(1);
    *limit + COUNTER.load(Ordering::SeqCst)
}

// SLOT.set(1) in a comment
const NOTE: &str = "SLOT.set(1)";
