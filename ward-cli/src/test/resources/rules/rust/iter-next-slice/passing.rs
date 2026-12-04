use std::collections::{HashSet, VecDeque};

pub fn first_of_slice(v: &[i32]) -> Option<&i32> {
    v.first()
}

pub fn first_mut(v: &mut [i32]) -> Option<&mut i32> {
    v.iter_mut().next()
}

pub fn first_of_deque(d: &VecDeque<i32>) -> Option<&i32> {
    d.iter().next()
}

pub fn any_of_set(s: &HashSet<i32>) -> Option<&i32> {
    s.iter().next()
}

pub fn through_a_reference(v: &[i32]) -> Option<&i32> {
    v.iter().next()
}

pub fn through_a_vec_reference(v: &Vec<i32>) -> Option<&i32> {
    v.iter().next()
}

pub fn generic<T: Source>(source: &T) -> Option<u8> {
    source.iter().next()
}

pub trait Source {
    fn iter(&self) -> std::vec::IntoIter<u8>;
}

pub struct Own {
    inner: Vec<u8>,
}

impl Own {
    pub fn iter(&self) -> std::slice::Iter<'_, u8> {
        self.inner.iter()
    }

    pub fn head(&self) -> Option<&u8> {
        self.iter().next()
    }
}
