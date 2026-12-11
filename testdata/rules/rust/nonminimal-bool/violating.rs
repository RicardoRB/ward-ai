pub fn differ(a: u32, b: u32) -> bool {
    !(a == b)
}

pub fn same(a: u32, b: u32) -> bool {
    !(a != b)
}
