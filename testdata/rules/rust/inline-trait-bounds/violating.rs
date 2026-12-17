pub fn show<T: Clone>(value: &T) -> T {
    value.clone()
}

pub struct Wrapper<T: Copy> {
    inner: T,
}
