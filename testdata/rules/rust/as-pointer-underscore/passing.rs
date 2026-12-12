fn pointer(x: &u32) -> *const u32 {
    x as *const u32
}

fn plain(x: u32) -> u64 {
    x as u64
}

fn text() -> &'static str {
    "x as *const _"
}
// x as *const _
