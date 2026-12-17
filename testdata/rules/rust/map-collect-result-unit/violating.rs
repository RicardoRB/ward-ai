fn store(values: &[u32]) -> Result<(), String> {
    values.iter().map(|v| save(*v)).collect::<Result<(), String>>()
}
fn save(_v: u32) -> Result<(), String> {
    Ok(())
}
