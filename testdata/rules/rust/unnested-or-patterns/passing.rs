pub fn small(o: Option<u32>) -> bool {
    match o {
        Some(1 | 2) => true,
        _ => false,
    }
}

pub fn kinds(r: Result<u32, u32>) -> bool {
    match r {
        Ok(1) | Err(2) => true,
        _ => false,
    }
}

// Some(1) | Some(2) => true
pub fn described() -> &'static str {
    "Some(1) | Some(2) => true"
}
