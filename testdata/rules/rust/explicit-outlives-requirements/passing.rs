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

pub struct Core<'s, M: 's, S> {
    config: &'s Config,
    matcher: M,
    sink: S,
}
