pub struct View<'a, T: 'a> {
    pub item: &'a T,
}

pub struct Slots<'s, M: 's> {
    matcher: &'s mut M,
}

struct Sliced<'a, T: 'a> {
    items: &'a [T],
}

struct Listed<'a, T: 'a> {
    items: &'a mut Vec<T>,
}

struct Paired<'a, T: 'a> {
    pair: &'a (T, u8),
}

struct Mapped<'a, K: 'a, V> {
    map: &'a HashMap<K, V>,
}

struct Walked<'a, T: 'a> {
    items: std::slice::Iter<'a, T>,
}

struct Borrowed<'a, T: 'a> {
    value: Ref<'a, T>,
}

struct Wrapped<'a, T: 'a> {
    inner: Sliced<'a, T>,
}
