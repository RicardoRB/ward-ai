fn pick(values: &[u32], text: &str) -> (Option<&u32>, Option<&str>) {
    let a = values.get(2);
    let b = text.get(1..3);
    let array = [1, 2, 3];
    let note = "values[2]";
    // values[2]
    let _ = (array, note);
    (a, b)
}
