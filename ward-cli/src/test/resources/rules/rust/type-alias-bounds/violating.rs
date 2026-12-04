use std::fmt::Debug;

pub type Shown<T: Debug> = Vec<T>;

pub type Pair<A: Clone, B> = (A, B);
