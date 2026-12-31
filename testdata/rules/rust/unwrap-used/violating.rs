pub fn read(o: Option<i32>) -> i32 {
    o.unwrap()
}

pub const fn outer() -> fn(Option<u8>) -> u8 {
    |value| value.unwrap()
}

pub const fn holder() {
    fn inner(value: Option<u8>) -> u8 {
        value.unwrap()
    }
}

const fn read(value: Option<u8>) -> u8 {
    value.unwrap()
}
