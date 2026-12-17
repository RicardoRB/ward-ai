fn parse(text: &str) -> Result<u32, String> {
    let n: u32 = text.len() as u32;
    Err("bad".to_string())?;
    Ok(n)
}

fn early(flag: bool) -> Result<(), String> {
    if flag {
        return Err(String::from("flag"))?;
    }
    Ok(())
}
