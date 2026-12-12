pub unsafe fn read_first(data: *const u8) -> u8 {
    *data
}

pub fn safe_ref(data: &u8) -> u8 {
    *data
}

pub fn only_passes(data: *const u8) -> *const u8 {
    data
}

fn private(data: *const u8) -> u8 {
    unsafe { *data }
}

pub fn notes() {
    let note = "pub fn read(p: *const u8) -> u8 { unsafe { *p } }";
    // pub fn read(p: *const u8) -> u8 { unsafe { *p } }
    let _ = note;
}
