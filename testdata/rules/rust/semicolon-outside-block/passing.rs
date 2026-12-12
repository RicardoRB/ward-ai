unsafe fn raw(value: *mut u32) {
    unsafe { *value = 1 };
    {
        helper()
    };
    unsafe {
        *value = 1;
        *value = 2;
    }
    let note = "unsafe { *value = 1; }";
    // unsafe { *value = 1; }
    let _ = note;
}
fn helper() {}
