use std::collections::HashSet;
fn count(values: &[u32]) -> usize {
    values.iter().collect::<Vec<_>>().len()
}
fn empty(values: &[u32]) -> bool {
    values.iter().map(|v| v + 1).collect::<HashSet<_>>().is_empty()
}
fn has(values: &[u32]) -> bool {
    values.iter().collect::<Vec<_>>().contains(&&3)
}
