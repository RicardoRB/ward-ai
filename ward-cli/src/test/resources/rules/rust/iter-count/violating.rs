use std::collections::{BTreeSet, HashMap, VecDeque};

pub fn of_slice(v: &[i32]) -> usize {
    v.iter().count()
}

pub fn of_vec(v: Vec<i32>) -> usize {
    v.iter().count()
}

pub fn of_vec_reference(v: &Vec<i32>) -> usize {
    v.iter().count()
}

pub fn of_mut_vec(mut v: Vec<i32>) -> usize {
    v.iter_mut().count()
}

pub fn of_map(m: HashMap<String, i32>) -> usize {
    m.iter().count()
}

pub fn of_deque(d: VecDeque<u8>) -> usize {
    d.iter().count()
}

pub fn of_set(s: BTreeSet<u8>) -> usize {
    s.iter().count()
}
