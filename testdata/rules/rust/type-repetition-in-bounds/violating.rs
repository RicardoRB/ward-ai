pub fn show<T>(value: T) -> String
where
    T: std::fmt::Display,
    T: Clone,
{
    value.to_string()
}

pub fn pair<K, V>(key: K, value: V) -> usize
where
    K: Ord,
    V: Clone,
    K: Copy,
{
    let _ = (key, value);
    0
}
