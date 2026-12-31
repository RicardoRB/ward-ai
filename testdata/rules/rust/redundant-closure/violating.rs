fn double(x: &i32) -> i32 {
    *x * 2
}

pub fn all(v: &[i32]) -> Vec<i32> {
    v.iter().map(|x| double(x)).collect()
}

fn scale(x: i32) -> i32 {
    x * 2
}

pub fn owned(v: Vec<i32>) -> Vec<i32> {
    v.into_iter().map(|x| scale(x)).collect()
}

pub fn annotated(v: Vec<i32>) -> Vec<i32> {
    v.into_iter().map(|x: i32| scale(x)).collect()
}

#[must_use]
fn shout(x: i32) -> i32 {
    x
}

pub fn marked(v: Vec<i32>) -> Vec<i32> {
    v.into_iter().map(|x| shout(x)).collect()
}

#[doc = "track_caller"]
fn documented(value: u8) -> u8 {
    value
}

fn mapped(values: Vec<u8>) -> Vec<u8> {
    values.into_iter().map(|value| documented(value)).collect()
}
