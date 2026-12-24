mod ext;
use std::collections::{BTreeMap, HashMap, HashSet};

pub fn sizes(names: &[String]) -> usize {
    let mut seen: HashSet<&str> = HashSet::new();
    seen.extend(names.iter().map(String::as_str));
    let count = seen.len();
    drop(seen);
    count
}
pub fn maps(owned: HashMap<u8, String>, tree: BTreeMap<u8, String>, list: Vec<u8>, nums: BTreeMap<u8, u8>) {
    drop(owned);
    drop(tree);
    drop(list);
    drop(nums);
}
pub fn call_break(read: impl Fn() -> i32, top: usize) -> usize {
    let n = loop {
        let n = read();
        if n >= 0 {
            break (n as usize).min(top);
        }
    };
    n + 1
}
pub fn paren_break(read: impl Fn() -> i32) -> i32 {
    let n = loop {
        let n = read();
        if n >= 0 {
            break (n);
        }
    };
    n + 1
}
pub fn plain_break(read: impl Fn() -> i32) -> i32 {
    let n = loop {
        let n = read();
        if n >= 0 {
            break n;
        }
    };
    n + 1
}
