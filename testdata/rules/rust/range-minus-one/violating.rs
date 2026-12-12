fn count(n: usize) -> usize {
    let mut total = 0;
    for i in 0..=n - 1 {
        total += i;
    }
    for i in 1..=(n - 1) {
        total += i;
    }
    total
}
