pub fn read(o: Option<i32>) -> i32 {
    o.expect("a value")
}

pub const fn outer() -> fn(Option<u8>) -> u8 {
    |value| value.expect("value")
}

const fn read(value: Option<u8>) -> u8 {
    value.expect("set")
}
