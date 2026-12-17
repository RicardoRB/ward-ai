pub fn first(o: Option<u32>) -> u32 {
    let Some(v) = o else { return 0 };
    v
}

pub fn second(o: Option<u32>) -> u32 {
    let v = match o {
        Some(v) => v + 1,
        None => return 0,
    };
    v
}

// let v = match o { Some(v) => v, None => return 0 };
pub fn described() -> &'static str {
    "let v = match o { Some(v) => v, None => return 0 };"
}

pub fn parse(text: &str) -> Result<u8, String> {
    let value = match text.parse::<u8>() {
        Ok(value) => value,
        Err(error) => return Err(error.to_string()),
    };
    Ok(value)
}
