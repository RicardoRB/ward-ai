use std::cell::Cell;
use std::sync::atomic::{AtomicUsize, Ordering};

const COUNTER: AtomicUsize = AtomicUsize::new(0);
const SLOT: Cell<u8> = Cell::new(0);

fn bump() -> usize {
    COUNTER.fetch_add(1, Ordering::SeqCst);
    let slot = &SLOT;
    slot.set(2);
    COUNTER.load(Ordering::SeqCst)
}
