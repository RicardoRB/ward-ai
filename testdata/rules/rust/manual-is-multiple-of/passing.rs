fn even(a: u32, b: u32) -> bool {
    let odd = a % 2 == 1;
    let scaled = a % b > 0;
    let multiple = a.is_multiple_of(b);
    let sum = a + b == 0;
    let text = "a % 2 == 0";
    // a % 2 == 0
    odd && scaled && multiple && sum && text.is_empty()
}
