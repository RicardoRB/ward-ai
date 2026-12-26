fn parse(text: &str) -> Result<u32, std::num::ParseIntError> {
    let value = text.parse::<u32>()?;
    let note = "text.parse::<u32>().unwrap()";
    // text.parse::<u32>().unwrap()
    let _ = note;
    Ok(value)
}

fn forced(text: &str) -> u32 {
    text.parse::<u32>().unwrap()
}

#[test]
fn parsed() -> Result<(), String> {
    let value: u32 = "1".parse().unwrap();
    let _ = value;
    Ok(())
}

#[tokio::test]
async fn parsed_async() -> Result<(), String> {
    let value: u32 = "1".parse().unwrap();
    let _ = value;
    Ok(())
}

#[cfg(test)]
mod tests {
    fn helper(text: &str) -> Result<u32, String> {
        Ok(text.parse::<u32>().unwrap())
    }
}
