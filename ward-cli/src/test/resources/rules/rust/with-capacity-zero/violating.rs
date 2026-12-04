use std::collections::{HashMap, HashSet, VecDeque};

pub fn fresh() -> (Vec<u8>, String, VecDeque<u8>, HashMap<u8, u8>, HashSet<u8>) {
    let a: Vec<u8> = Vec::with_capacity(0);
    let b = String::with_capacity(0);
    let c: VecDeque<u8> = VecDeque::with_capacity(0);
    let d: HashMap<u8, u8> = HashMap::with_capacity(0);
    let e = HashSet::<u8>::with_capacity(0);
    (a, b, c, d, e)
}
