pub fn total(values: &[u32]) -> Vec<u32> {
    values.iter().cloned().collect()
}

pub fn first(values: &[u8]) -> Option<u8> {
    values.first().cloned()
}

pub fn pairs(values: &[(u8, bool)]) -> Vec<(u8, bool)> {
    values.iter().cloned().collect()
}

pub fn slot(value: Option<&mut u32>) -> Option<u32> {
    value.cloned()
}
