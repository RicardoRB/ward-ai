pub struct Handle(*mut u8);

// SAFETY: the pointer is owned by the handle alone
#[allow(unsafe_code)]
unsafe impl Send for Handle {}

pub fn above(p: *const i32) -> i32 {
    // SAFETY: the caller keeps `p` valid
    unsafe { *p }
}

pub fn statement(p: *const i32) -> i32 {
    // SAFETY: the caller keeps `p` valid
    let n = pick(
        1,
        unsafe { *p },
    );
    n
}

pub fn same_line(p: *const i32) -> i32 {
    unsafe { *p } // SAFETY: the caller keeps `p` valid
}

pub fn block_comment(p: *const i32) -> i32 {
    /* SAFETY: the caller keeps `p` valid */
    unsafe { *p }
}

pub fn multi_line(p: *const i32) -> i32 {
    // SAFETY: the caller keeps `p` valid,
    // and nothing else writes through it.
    unsafe { *p }
}

pub unsafe fn raw(p: *const i32) -> i32 {
    *p
}

pub unsafe trait Marker {}

#[cfg(test)]
mod tests {
    fn in_test_module(p: *const i32) -> i32 {
        unsafe { *p }
    }
}

#[test]
fn test_function() {
    let p = &1 as *const i32;
    let n = unsafe { *p };
}
