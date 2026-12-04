pub fn first(o: Option<i32>) -> Option<i32> {
    if o.is_none() {
        return None;
    }
    Some(1)
}

pub fn second(o: Option<i32>) -> Option<i32> {
    let v = match o {
        Some(v) => v,
        None => return None,
    };
    Some(v)
}

pub fn third(r: Result<i32, String>) -> Result<i32, String> {
    let v = match r {
        Ok(v) => v,
        Err(e) => return Err(e),
    };
    Ok(v)
}
