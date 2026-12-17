pub fn dup<T: Clone + Clone>(value: T) -> T {
    value.clone()
}

pub fn dup_where<T>(value: T) -> T
where
    T: Copy + std::fmt::Debug + Copy,
{
    value
}
