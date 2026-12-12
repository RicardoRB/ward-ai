pub fn first(v: &[u32]) -> u32 {
    v[0]
}

pub fn maybe(v: &[u32]) -> Option<&u32> {
    v.get(0)
}

pub fn handled(v: &[u32]) -> u32 {
    *v.get(0).unwrap_or(&0)
}

// v.get(0).unwrap()
pub fn described() -> &'static str {
    "v.get(0).unwrap()"
}
