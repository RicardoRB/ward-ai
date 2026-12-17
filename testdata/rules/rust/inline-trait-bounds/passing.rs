pub fn show<T>(value: &T) -> T
where
    T: Clone,
{
    value.clone()
}

pub fn plain<T>(value: T) -> T {
    let text = "fn f<T: Clone>(x: T)";
    // fn f<T: Clone>(x: T)
    let _ = text;
    value
}

pub struct Wrapper<T> {
    inner: T,
}
