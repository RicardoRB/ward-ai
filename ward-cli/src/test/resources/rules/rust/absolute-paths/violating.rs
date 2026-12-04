pub fn first() {
    let _ = std::collections::HashMap::<u8, u8>::new();
}

pub fn second() -> std::collections::BTreeMap<u8, u8> {
    std::collections::BTreeMap::new()
}
