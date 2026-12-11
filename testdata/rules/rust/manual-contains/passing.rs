fn has(values: &[u32], wanted: &u32) -> (bool, bool, bool) {
    let a = values.contains(wanted);
    let b = values.iter().any(|v| v > wanted);
    let c = values.iter().any(|v| v == wanted && *v > 1);
    let text = "values.iter().any(|v| v == wanted)";
    // values.iter().any(|v| v == wanted)
    let _ = text;
    (a, b, c)
}
