pub fn copy(v: &[String]) -> Vec<String> {
    v.iter().cloned().collect()
}

pub fn unboxed(v: Vec<Box<u8>>) -> Vec<u8> {
    v.into_iter().map(|b| *b).collect()
}

pub fn owned(names: Vec<String>) -> Vec<String> {
    names.into_iter().map(|s| s.clone()).collect()
}

pub fn generic<T>(v: &[T]) -> Vec<&T> {
    v.iter().map(|x| x.clone()).collect()
}

pub fn unknown(source: Source) -> Vec<u8> {
    let items = source.load();
    items.iter().map(|x| x.clone()).collect()
}
