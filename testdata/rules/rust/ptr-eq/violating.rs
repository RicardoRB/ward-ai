fn same(a: &u32, b: &u32) -> bool {
    a as *const u32 == b as *const u32
}

fn same_parens(a: &u32, b: &u32) -> bool {
    (a as *const _) != (b as *const _)
}
