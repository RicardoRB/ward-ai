fn checked(values: &[u32]) -> u32 {
    assert!(values.len() > 2);
    values[0] + values[1] + values[2]
}
fn guarded(values: &[u32]) -> u32 {
    if values.len() < 3 {
        return 0;
    }
    values[0] + values[1] + values[2]
}
fn two(values: &[u32]) -> u32 {
    values[0] + values[1]
}
fn other(a: &[u32], b: &[u32]) -> u32 {
    a[0] + a[1] + b[2]
}

// values[0] + values[1] + values[2] in a comment
const NOTE: &str = "values[0] + values[1] + values[2]";
