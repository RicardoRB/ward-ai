pub fn other_value(o: Option<i32>) -> Option<i32> {
    if o.is_none() {
        return Some(0);
    }
    Some(1)
}

pub fn changed_error(r: Result<i32, String>) -> Result<i32, String> {
    let v = match r {
        Ok(v) => v,
        Err(e) => return Err(format!("failed: {e}")),
    };
    Ok(v)
}

pub fn does_more(o: Option<i32>) -> Option<i32> {
    if o.is_none() {
        println!("none");
        return None;
    }
    Some(1)
}
