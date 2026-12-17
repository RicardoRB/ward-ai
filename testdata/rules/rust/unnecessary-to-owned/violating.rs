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
