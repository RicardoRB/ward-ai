pub fn first(r: Result<u32, String>) -> Result<u32, String> {
    if let Err(e) = r {
        return Err(e);
    }
    Ok(1)
}

pub fn second(o: Option<u32>) -> Option<u32> {
    let v = match o {
        Some(v) => v,
        None => return None,
    };
    Some(v)
}

pub fn third(r: Result<u32, String>) -> Result<u32, String> {
    let v = match r {
        Ok(v) => v,
        Err(e) => return Err(e),
    };
    Ok(v)
}
