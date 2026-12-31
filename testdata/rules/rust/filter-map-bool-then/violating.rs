fn big(values: &[u32]) -> Vec<u32> {
    values.iter().filter_map(|v| (*v > 3).then(|| *v * 2)).collect()
}
fn small(values: &[u32]) -> Vec<u32> {
    values.iter().filter_map(|v| (*v < 3).then_some(*v)).collect()
}

fn chained(values: &[u32], more: impl Iterator<Item = u32>) {
    let _ = (0..10).filter_map(|v| (v > 1).then_some(v));
    let _ = values.iter().map(double).filter_map(|v| (v > 1).then_some(v));
    let _ = more.filter_map(|v| (v > 1).then_some(v));
    let doubled = values.iter().copied();
    let _ = doubled.filter_map(|v| (v > 1).then_some(v));
}
