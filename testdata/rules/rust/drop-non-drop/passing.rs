use std::collections::{BTreeMap, BTreeSet, BinaryHeap, HashMap, HashSet, LinkedList, VecDeque};

struct Plain {
    count: u32,
}

struct Guard;

impl Drop for Guard {
    fn drop(&mut self) {}
}

struct Holder {
    name: String,
}

pub fn run(guard: Guard, holder: Holder, plain: &Plain, number: u32, names: Vec<u8>) {
    drop(guard);
    drop(holder);
    drop(plain);
    drop(number);
    drop(names);
    drop(());
}

pub fn generic<T>(value: T) {
    drop(value);
}

mod mine {
    pub fn drop<T>(_: T) {}
}

pub fn own(plain: Plain) {
    mine::drop(plain);
}

pub fn lets_go(plain: Plain) {
    let _kept = plain;
}

struct Index {
    seen: HashSet<u32>,
}

enum Store {
    Empty,
    Keyed(HashMap<u32, u32>),
}

pub fn collections(map: HashMap<u8, u8>, set: HashSet<u8>, tree: BTreeMap<u8, u8>, sorted: BTreeSet<u8>) {
    drop(map);
    drop(set);
    drop(tree);
    drop(sorted);
}

pub fn queues(queue: VecDeque<u8>, heap: BinaryHeap<u8>, list: LinkedList<u8>, index: Index, store: Store) {
    drop(queue);
    drop(heap);
    drop(list);
    drop(index);
    drop(store);
}

struct Wrapper {
    inner: elsewhere::Thing,
}

enum Choice {
    Nothing,
    Something(elsewhere::Thing),
}

pub fn unknown(thing: elsewhere::Thing, wrapper: Wrapper, choice: Choice) {
    drop(thing);
    drop(wrapper);
    std::mem::forget(choice);
}
