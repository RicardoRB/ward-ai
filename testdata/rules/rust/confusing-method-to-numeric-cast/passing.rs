fn cast() -> usize {
    let a = f32::max(1.0, 2.0) as usize;
    let b = u32::MAX as u64;
    let c = i8::MIN as i64;
    let is_hex = u8::is_ascii_hexdigit as fn(&u8) -> bool;
    let _ = is_hex;
    let note = "f32::max as usize";
    // f32::max as usize
    let _ = note;
    a + b as usize + c as usize
}
