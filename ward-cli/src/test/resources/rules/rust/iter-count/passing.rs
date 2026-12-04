use std::collections::{HashMap, VecDeque};

pub fn of_slice(v: &[i32]) -> usize {
    v.len()
}

pub fn evens(v: &[i32]) -> usize {
    v.iter().filter(|x| **x % 2 == 0).count()
}

pub fn letters(s: &str) -> usize {
    s.chars().count()
}

pub fn lines(s: &str) -> usize {
    s.lines().count()
}

pub fn map_behind_a_reference(m: &HashMap<String, i32>) -> usize {
    m.iter().count()
}

pub fn deque_behind_a_reference(d: &VecDeque<u8>) -> usize {
    d.iter().count()
}

pub struct Custom {
    items: Vec<u8>,
}

impl Custom {
    pub fn iter(&self) -> std::slice::Iter<'_, u8> {
        self.items.iter()
    }

    pub fn size(&self) -> usize {
        self.iter().count()
    }
}

pub fn generic<T: IntoIterator>(items: T) -> usize {
    items.into_iter().count()
}
