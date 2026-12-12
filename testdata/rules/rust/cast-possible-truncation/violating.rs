pub fn narrow(wide: u64, float: f64) -> (u8, f32) {
    let byte = wide as u8;
    let single = float as f32;
    (byte, single)
}
