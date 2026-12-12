pub fn first(p: &(String, u32)) -> usize {
    let (name, _) = p;
    name.len()
}

// let (ref name, _) = *p;
pub fn described() -> &'static str {
    "let (ref name, _) = *p;"
}
