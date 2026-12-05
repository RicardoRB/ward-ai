pub fn find_map(v: &[Option<i32>]) -> Option<i32> {
    v.iter().find_map(|x| *x)
}

pub fn other_test(v: &[Option<i32>]) -> Option<i32> {
    v.iter().find(|x| x.is_none()).map(|x| x.unwrap_or(0))
}
