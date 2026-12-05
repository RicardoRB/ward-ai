use std::collections::HashMap;

pub fn indexed(v: &[i32]) -> i32 {
    v[1]
}

pub fn checked(v: &[i32]) -> i32 {
    *v.get(1).unwrap_or(&0)
}

pub fn unknown_type(m: &HashMap<usize, i32>) -> i32 {
    *m.get(&1).unwrap()
}
