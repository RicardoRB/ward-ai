fn convert(x: u32) -> u64 {
    x as u64
}

fn pointer(x: &u32) -> *const u32 {
    x as *const u32
}

fn ignored(x: u32) {
    let _ = x;
}

fn text() -> &'static str {
    "x as _"
}
// x as _
