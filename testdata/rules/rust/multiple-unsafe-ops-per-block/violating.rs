pub unsafe fn raw_read(p: *const u8) -> u8 {
    *p
}

static mut COUNTER: u32 = 0;

pub fn two_calls(p: *const u8) -> u8 {
    unsafe {
        let a = raw_read(p);
        let b = raw_read(p);
        a + b
    }
}

pub fn deref_and_call(p: *const u8) -> u8 {
    unsafe { raw_read(p) + *p }
}

pub fn counter_twice() -> u32 {
    unsafe {
        COUNTER += 1;
        COUNTER
    }
}

pub fn method_and_deref(v: &Vec<u8>, p: *mut u8) {
    unsafe {
        *p = 1;
        let _ = v.get_unchecked(0);
    }
}

pub fn outer(p: *const u8) -> u8 {
    unsafe {
        let a = raw_read(p);
        let b = unsafe { raw_read(p) };
        a + b + raw_read(p)
    }
}
