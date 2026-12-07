fn double(x: &i32) -> i32 {
    *x * 2
}

pub fn all(v: &[i32]) -> Vec<i32> {
    v.iter().map(double).collect()
}

fn width(s: &str) -> usize {
    s.len()
}

pub fn widest(v: &[&str]) -> Option<usize> {
    v.iter().map(|s| width(s)).max()
}

pub fn unknown(v: Vec<i32>) -> Vec<i32> {
    v.into_iter().map(|x| undefined(x)).collect()
}

pub fn generic(v: Vec<i32>) -> Vec<String> {
    v.into_iter().map(|x| show(x)).collect()
}

fn show(x: impl std::fmt::Display) -> String {
    x.to_string()
}
