struct Pair<A, B> {
    first: A,
    second: B,
}

impl<A, B> Pair<B, A> {
    fn first(&self) -> &B {
        &self.first
    }
}

impl<T: Clone, U> Pair<U, T> {
    fn id(&self) {}
}
