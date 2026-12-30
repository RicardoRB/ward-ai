fn none() -> usize {
    let a: [u32; 0] = [];
    [].iter().count() + None::<u32>.into_iter().count() + a.len()
}
// stays high certainty: the receiver is an empty array or None

fn both_empty(flag: bool) {
    let a = if flag { None.into_iter() } else { None.into_iter() };
}
