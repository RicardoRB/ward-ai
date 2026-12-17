fn total(values: &[u32]) -> Option<u32> {
    values.iter().try_fold(0u32, |acc, x| acc.checked_add(*x))
}
fn sum(values: &[u32]) -> u32 {
    let note = "values.iter().fold(Some(0), |a, b| a)";
    // values.iter().fold(Some(0), |a, b| a)
    let _ = note;
    values.iter().fold(0, |acc, x| acc + x)
}
