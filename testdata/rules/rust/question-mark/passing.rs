pub fn first(r: Result<u32, String>) -> Result<u32, String> {
    let v = r?;
    if let Err(e) = r {
        return Err(format!("wrapped {e}"));
    }
    Ok(v)
}

pub fn second(o: Option<u32>) -> Option<u32> {
    let v = match o {
        Some(v) => v + 1,
        None => return None,
    };
    Some(v)
}

// if let Err(e) = r { return Err(e); }
pub fn described() -> &'static str {
    "if let Err(e) = r { return Err(e); }"
}
