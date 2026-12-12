struct Pair<A, B> {
    first: A,
    second: B,
}

impl<A, B> Pair<A, B> {
    fn first(&self) -> &A {
        &self.first
    }
}

impl<A> Pair<A, A> {
    fn same(&self) {}
}

// impl<A, B> Pair<B, A> in a comment
const NOTE: &str = "impl<A, B> Pair<B, A>";
