fn count(values: &[u32]) -> usize {
    let all: Vec<u32> = values.iter().copied().collect();
    let kept = values.iter().collect::<Vec<_>>();
    let note = "values.iter().collect::<Vec<_>>().len()";
    // values.iter().collect::<Vec<_>>().len()
    let _ = (all, kept, note);
    values.iter().count()
}
fn distinct(values: &[u32]) -> usize {
    values.iter().collect::<std::collections::BTreeSet<_>>().len()
}
