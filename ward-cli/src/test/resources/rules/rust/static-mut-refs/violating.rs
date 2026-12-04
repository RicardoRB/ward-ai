static mut COUNTER: i32 = 0;

pub fn bump() -> i32 {
    let reference = unsafe { &mut COUNTER };
    *reference += 1;
    *reference
}
