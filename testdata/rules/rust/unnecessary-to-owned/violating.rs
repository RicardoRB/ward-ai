use std::path::Path;

fn takes(text: &str) -> usize {
    text.len()
}

fn sum(values: &[u32]) -> u32 {
    values.iter().sum()
}

fn open(path: &Path) -> bool {
    path.exists()
}

pub fn by_string(name: &str) -> usize {
    takes(&name.to_string())
}

pub fn by_owned(name: &str) -> usize {
    takes(&name.to_owned())
}

pub fn by_vec(values: &[u32]) -> u32 {
    sum(&values.to_vec())
}

pub fn by_path(path: &Path) -> bool {
    open(&path.to_path_buf())
}

pub fn pattern(text: &str, needle: &str) -> bool {
    text.contains(&needle.to_string())
}

pub fn joined(base: &Path, tail: &Path) -> bool {
    base.join(&tail.to_path_buf()).exists()
}

pub fn trimmed(name: &str) -> usize {
    let size = name.to_string().trim().len();
    size
}

pub fn upper(name: &str) -> String {
    let loud = name.to_owned().to_uppercase();
    loud
}

pub fn walk(values: &[u32]) -> u32 {
    let mut total = 0;
    for value in values.to_vec().iter() {
        total += value;
    }
    for value in &values.to_vec() {
        total += value;
    }
    for value in values.to_vec() {
        total += value;
    }
    total
}

fn measure<T: AsRef<str>>(text: T) -> usize {
    text.as_ref().len()
}

fn total(values: impl AsRef<[u32]>) -> u32 {
    values.as_ref().iter().sum()
}

pub fn generic(name: &str, values: &[u32]) -> usize {
    measure(name.to_string()) + measure(name.to_owned()) + total(values.to_vec()) as usize
}

pub fn tail(name: &str) -> usize {
    name.to_string().trim().len()
}
