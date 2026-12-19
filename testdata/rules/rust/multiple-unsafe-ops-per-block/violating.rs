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

pub fn in_macro_args(p: *const u8) -> String {
    unsafe { format!("{}", raw_read(p) + *p) }
}

pub union Bits {
    pub whole: u32,
    pub parts: [u8; 4],
}

pub fn union_reads(bits: Bits) -> u8 {
    unsafe { bits.whole as u8 + bits.parts[0] }
}

pub fn macro_and_call(p: *const u8) {
    unsafe { println!("{}", *p); let _ = raw_read(p); }
}
