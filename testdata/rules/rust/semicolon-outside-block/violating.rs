unsafe fn raw(value: *mut u32) {
    unsafe { *value = 1; }
    {
        helper();
    }
}
fn helper() {}
