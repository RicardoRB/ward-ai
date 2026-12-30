fn one() -> usize {
    [1].into_iter().count() + Some(1).into_iter().count()
}
// stays high certainty: the receiver is an array or Some literal

fn both_full(flag: bool) {
    let a = if flag { Some(1).into_iter() } else { Some(2).into_iter() };
}

fn inside_a_branch(flag: bool) -> usize {
    if flag {
        let first = Some(1).into_iter().count();
        first
    } else {
        None::<u8>.into_iter().map(usize::from).sum::<usize>() + [].iter().count()
    }
}
