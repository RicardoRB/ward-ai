fn check(value: Option<u32>, plain: u32) -> bool {
    if let Some(1) = value {
        return true;
    }
    if let 5 = plain {
        return true;
    }
    false
}
