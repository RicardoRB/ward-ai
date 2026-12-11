fn one() -> usize {
    [1].into_iter().count() + Some(1).into_iter().count()
}
// stays high certainty: the receiver is an array or Some literal
