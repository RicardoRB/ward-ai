pub fn first() -> Option<i32> {
    let mut iter = [1, 2, 3].into_iter();
    iter.by_ref().peekable().peek().copied()
}
