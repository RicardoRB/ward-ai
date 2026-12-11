fn one() -> usize {
    [1].into_iter().count() + Some(1).into_iter().count()
}
