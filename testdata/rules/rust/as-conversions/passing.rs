use std::fmt::Display as Shown;

fn widen(small: u8, wide: i64) -> (u32, i32) {
    let a = u32::from(small);
    let b = i32::try_from(wide).unwrap_or(0);
    let text = "small as u32";
    // small as u32
    let _ = text;
    (a, b)
}
