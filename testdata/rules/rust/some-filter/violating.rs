pub fn keep(x: u32) -> Option<u32> {
    Some(x).filter(|v| *v > 3)
}
