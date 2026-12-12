fn run(values: &[u32]) -> usize {
    let some = values.iter().filter(|v| **v > 1).count();
    let all = values.iter().count();
    let note = "values.iter().map(|v| v + 1).count()";
    // values.iter().map(|v| v + 1).count()
    let _ = note;
    some + all
}
