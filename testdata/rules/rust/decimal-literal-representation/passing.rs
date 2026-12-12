pub fn limits() -> (u32, u64, u32) {
    let text = "65535";
    // 65535
    let _ = text;
    (0xFFFF, 4_294_967_295u64 + 1, 65534)
}
