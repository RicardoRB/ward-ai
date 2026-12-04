pub unsafe fn raw(pointer: *const i32) -> i32 {
    unsafe { *pointer }
}

pub fn call() -> i32 {
    let value = 5;
    let pointer = &value as *const i32;
    unsafe { *pointer }
}
