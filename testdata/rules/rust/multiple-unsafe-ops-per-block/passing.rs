pub unsafe fn raw_read(p: *const u8) -> u8 {
    *p
}

static mut COUNTER: u32 = 0;

pub fn one(p: *const u8) -> u8 {
    unsafe { raw_read(p) }
}

pub fn separate(p: *const u8) -> u8 {
    let a = unsafe { raw_read(p) };
    let b = unsafe { raw_read(p) };
    a + b
}

pub fn safe_calls(v: &[u8]) -> usize {
    unsafe { v.len() + v.iter().count() }
}

pub fn nested(p: *const u8) -> u8 {
    unsafe { raw_read(p) + unsafe { raw_read(p) } }
}

pub fn address_only() -> *const u32 {
    unsafe { &raw const COUNTER }
}

pub fn unresolved(p: *const u8) -> u8 {
    unsafe { missing(p) + other(p) }
}

pub unsafe fn whole_body(p: *const u8) -> u8 {
    raw_read(p) + *p
}

pub fn reference_deref(r: &u8) -> u8 {
    unsafe { *r + *r }
}
