fn big(values: &[u32]) -> Vec<u32> {
    values.iter().filter_map(|v| (*v > 3).then(|| *v * 2)).collect()
}
fn small(values: &[u32]) -> Vec<u32> {
    values.iter().filter_map(|v| (*v < 3).then_some(*v)).collect()
}
