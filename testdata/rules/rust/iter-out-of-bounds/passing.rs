pub fn inside() -> usize {
    [1, 2, 3].iter().skip(2).count()
}

pub fn exact() -> usize {
    [1, 2, 3].iter().take(3).count()
}

pub fn unknown(v: Vec<u8>) -> usize {
    v.iter().skip(9).count()
}
