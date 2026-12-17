pub fn check(ok: bool) -> Result<(), String> {
    if !ok {
        return Err(String::from("bad"));
    }
    let value = Ok::<u32, String>(1)?;
    let _ = value;
    Ok(())
}

// return Err(e)?;
pub fn described() -> &'static str {
    "return Err(e)?;"
}
