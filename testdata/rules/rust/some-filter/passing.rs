pub fn keep(x: u32) -> Option<u32> {
    if x > 3 { Some(x) } else { None }
}

pub fn clean(x: Option<u32>) -> Option<u32> {
    x.filter(|v| *v > 3)
}

// Some(x).filter(|v| *v > 3)
pub fn described() -> &'static str {
    "Some(x).filter(|v| *v > 3)"
}
