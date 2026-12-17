pub fn once<T: Clone + Send>(value: T) -> T {
    value.clone()
}

pub fn twice<T: Clone, U: Clone>(left: T, right: U) -> (T, U) {
    (left.clone(), right.clone())
}

pub fn text() -> &'static str {
    // fn f<T: Clone + Clone>()
    "fn f<T: Clone + Clone>()"
}
