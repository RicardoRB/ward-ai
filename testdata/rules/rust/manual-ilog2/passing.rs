fn log(value: u32) -> (u32, u32, u32) {
    let a = value.ilog2();
    let b = 30 - value.leading_zeros();
    let c = 31 - value.trailing_zeros();
    let text = "31 - value.leading_zeros()";
    // 31 - value.leading_zeros()
    let _ = text;
    (a, b, c)
}
