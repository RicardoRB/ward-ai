pub fn call() -> u32 {
    (|| 1)()
}

pub fn call_with() -> u32 {
    (|x: u32| x + 1)(2)
}
