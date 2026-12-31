fn count(n: usize) -> usize {
    let mut total = 0;
    for i in 0..n + 1 {
        total += i;
    }
    for i in 1..(n + 1) {
        total += i;
    }
    total
}

fn used(v: &[u8], n: usize) {
    for i in 0..n + 1 {}
    let a = &v[1..n + 1];
    let b: Vec<usize> = (0..n + 1).collect();
    let c = (0..(n + 1)).contains(&n);
}

fn mapped(n: usize) -> usize {
    (0..n + 1).rev().count()
}
