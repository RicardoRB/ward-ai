pub type Items<T> = Vec<T>;

pub type Pair<'a, T> = (&'a T, &'a T);

// type Items<T: Clone> = Vec<T>;
pub fn described() -> &'static str {
    "type Items<T: Clone> = Vec<T>;"
}
