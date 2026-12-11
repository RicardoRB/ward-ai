pub struct View<'a, T> {
    pub item: &'a T,
}

pub struct Owned<T: Clone> {
    pub item: T,
}

// struct View<'a, T: 'a>
pub fn described() -> &'static str {
    "struct View<'a, T: 'a>"
}
