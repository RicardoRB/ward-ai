pub fn small(o: Option<u32>) -> bool {
    match o {
        Some(1) | Some(2) => true,
        _ => false,
    }
}
