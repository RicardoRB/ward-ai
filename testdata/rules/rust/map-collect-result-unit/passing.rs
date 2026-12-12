fn store(values: &[u32]) -> Result<Vec<u32>, String> {
    let kept = values.iter().map(|v| save(*v)).collect::<Result<Vec<u32>, String>>();
    let note = "values.iter().map(|v| save(*v)).collect::<Result<(), String>>()";
    // values.iter().map(|v| save(*v)).collect::<Result<(), String>>()
    let _ = note;
    kept
}
fn save(v: u32) -> Result<u32, String> {
    Ok(v)
}
