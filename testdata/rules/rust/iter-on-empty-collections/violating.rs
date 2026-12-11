fn none() -> usize {
    let a: [u32; 0] = [];
    [].iter().count() + None::<u32>.into_iter().count() + a.len()
}
