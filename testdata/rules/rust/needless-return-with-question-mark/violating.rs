pub fn check(ok: bool) -> Result<(), String> {
    if !ok {
        return Err(String::from("bad"))?;
    }
    Ok(())
}
