pub fn copy(v: &[String]) -> Vec<String> {
    v.iter().map(|s| s.clone()).collect()
}

pub fn copied(v: &[i32]) -> Vec<i32> {
    v.iter().map(|x| *x).collect()
}

pub fn named(names: Vec<String>) -> Vec<String> {
    names.iter().map(|s| s.clone()).collect()
}

pub fn path(names: Vec<String>) -> Vec<String> {
    names.iter().map(Clone::clone).collect()
}
