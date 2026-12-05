pub fn read(p: *const i32) -> i32 {
    unsafe { *p }
}

pub struct Handle(*mut u8);

unsafe impl Send for Handle {}

pub fn plain(p: *const i32) -> i32 {
    // a plain comment explains nothing
    let n = unsafe { *p };
    n
}

pub fn separated(p: *const i32) -> i32 {
    // SAFETY: the pointer is valid

    unsafe { *p }
}
