fn count(n: usize, m: usize) -> usize {
    let mut total = 0;
    for i in 0..n - 1 {
        total += i;
    }
    for i in 0..=n - 2 {
        total += i;
    }
    for i in 0..=m + 1 {
        total += i;
    }
    let text = "0..=n - 1";
    // 0..=n - 1
    total + text.len()
}

fn bounds(n: usize) -> std::ops::RangeInclusive<usize> {
    take(0..=n - 1);
    0..=n - 1
}

fn typed(n: usize) -> RangeInclusive<usize> {
    let r: RangeInclusive<usize> = (0..=n - 1);
    r
}
