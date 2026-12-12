pub fn clamp(x: u32, y: i8) -> (u32, i8) {
    (x.min(u32::MAX), y.max(i8::MIN))
}
