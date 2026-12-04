pub fn first(v: &[Option<i32>]) -> Option<i32> {
    v.iter().find(|x| x.is_some()).map(|x| x.unwrap())
}
