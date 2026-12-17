fn parse(text: &str) -> Result<u32, String> {
    let n: u32 = text.parse().map_err(|_| "bad".to_string())?;
    Ok(n)
}

fn early(flag: bool) -> Result<(), String> {
    if flag {
        return Err(String::from("flag"));
    }
    Ok(())
}

// Err("x")? in a comment is not code.
fn text() -> &'static str {
    "Err(\"x\")?"
}
