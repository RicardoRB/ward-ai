fn one() -> usize {
    [1].into_iter().count() + Some(1).into_iter().count()
}
// stays high certainty: the receiver is an array or Some literal

fn both_full(flag: bool) {
    let a = if flag { Some(1).into_iter() } else { Some(2).into_iter() };
}
