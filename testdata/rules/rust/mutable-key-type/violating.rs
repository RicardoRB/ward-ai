use std::cell::{Cell, RefCell};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::atomic::AtomicUsize;

struct Registry {
    by_cell: HashMap<Cell<u32>, String>,
    seen: HashSet<RefCell<String>>,
    ordered: BTreeSet<AtomicUsize>,
}
