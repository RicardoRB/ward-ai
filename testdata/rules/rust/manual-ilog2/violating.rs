fn log(value: u32, wide: u64) -> (u32, u32) {
    let a = 31 - value.leading_zeros();
    let b = 63_u32 - wide.leading_zeros();
    (a, b)
}
