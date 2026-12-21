fn check(value: u32) -> Result<u32, String> {
    debug_assert!(value < 100);
    let text = "panic!(\"zero\");";
    // panic!("zero");
    let _ = text;
    Ok(value)
}

fn fail(value: u32) -> u32 {
    if value == 0 {
        panic!("zero");
    }
    value
}

#[test]
fn checked() -> Result<(), String> {
    assert!(true);
    Ok(())
}

#[tokio::test]
async fn checked_async() -> Result<(), String> {
    assert!(true);
    Ok(())
}

#[cfg(test)]
mod tests {
    fn helper(value: u32) -> Result<u32, String> {
        assert!(value < 100);
        Ok(value)
    }
}
