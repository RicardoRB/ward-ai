pub fn limits(small: u8, big: i32) -> bool {
    let a = small > u8::MAX;
    let b = big < i32::MIN;
    let c = u8::MAX < small;
    a || b || c
}
