pub fn show<T>(value: T) -> String
where
    T: std::fmt::Display + Clone,
{
    value.to_string()
}

pub fn pair<K, V>(key: K, value: V) -> usize
where
    K: Ord,
    V: Clone,
{
    let _ = (key, value);
    0
}

pub fn assoc<I>(items: I) -> usize
where
    I: Iterator,
    I::Item: Copy,
{
    items.count()
}

pub fn text() -> &'static str {
    // where T: Display, T: Clone
    "where T: Display, T: Clone"
}
