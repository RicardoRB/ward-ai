fn reborrow(value: &u32, other: &mut u32) -> (&u32, &u32) {
    let a = &*value;
    let b = &*&mut *other;
    let text = "&*&number";
    // &*&number
    let _ = text;
    (a, b)
}
