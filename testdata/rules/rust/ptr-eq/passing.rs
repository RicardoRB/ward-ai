fn same(a: &u32, b: &u32) -> bool {
    std::ptr::eq(a, b)
}

fn one(a: &u32, b: *const u32) -> bool {
    (a as *const u32) == b
}

fn text() -> &'static str {
    "a as *const u32 == b as *const u32"
}
// a as *const u32 == b as *const u32
