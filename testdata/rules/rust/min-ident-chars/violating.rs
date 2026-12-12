fn mix(a: u32, count: u32) -> u32 {
    let b = a + count;
    let total = [1, 2].iter().map(|c| c + b).sum::<u32>();
    total
}
