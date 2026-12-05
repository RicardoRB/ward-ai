static mut COUNTER: i32 = 0;

pub fn bump() -> i32 {
    unsafe {
        COUNTER += 1;
        COUNTER
    }
}
