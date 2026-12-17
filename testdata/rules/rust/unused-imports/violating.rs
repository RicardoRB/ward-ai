use std::collections::HashMap;
use std::fmt::{self, Display as Shown};
use std::io::{Read, Write};
use std::collections::BTreeMap;
use std::collections::{BTreeSet, HashSet};
use std::rc::Rc as Shared;

pub fn run() {}

pub fn count(items: &[u8]) -> usize {
    let seen: HashSet<u8> = items.iter().copied().collect();
    seen.len()
}

pub fn lookup(map: &BTreeMap<u8, u8>) -> usize {
    map.len()
}
