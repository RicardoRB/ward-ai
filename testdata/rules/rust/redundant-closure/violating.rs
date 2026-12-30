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
