fn reborrow(value: &u32, number: u32) -> (&u32, &u32) {
    let a = &*&number;
    let b = &*&*value;
    (a, b)
}
