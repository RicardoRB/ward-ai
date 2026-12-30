fn count(n: usize, m: usize) -> usize {
    let mut total = 0;
    for i in 0..=n {
        total += i;
    }
    for i in 0..n + 2 {
        total += i;
    }
    for i in 0..m + n {
        total += i;
    }
    let text = "0..n + 1";
    // 0..n + 1
    total + text.len()
}

fn bounds(n: usize) -> std::ops::Range<usize> {
    let kept = 0..n + 1;
    take(0..n + 1);
    0..n + 1
}

fn typed(n: usize) -> Range<usize> {
    let r: Range<usize> = (0..n + 1);
    r
}
