fn big(values: &[u32]) -> Vec<u32> {
    let a = values.iter().filter(|v| **v > 3).map(|v| *v * 2).collect();
    let b: Vec<u32> = values.iter().filter_map(|v| v.checked_mul(2)).collect();
    let note = "values.iter().filter_map(|v| (*v > 3).then(|| *v))";
    // values.iter().filter_map(|v| (*v > 3).then(|| *v))
    let _ = (b, note);
    a
}
