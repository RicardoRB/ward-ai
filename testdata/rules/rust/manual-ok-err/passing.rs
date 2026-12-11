pub fn good(value: Result<u32, String>) -> Option<u32> {
    value.ok()
}

pub fn changed(value: Result<u32, String>) -> Option<u32> {
    match value {
        Ok(v) => Some(v + 1),
        Err(_) => None,
    }
}

pub fn logged(value: Result<u32, String>) -> Option<u32> {
    match value {
        Ok(v) => Some(v),
        Err(e) => {
            println!("{e}");
            None
        }
    }
}
