unsafe fn raw(value: *mut u32) {
    unsafe { *value = 1; }
    {
        println!("scoped");
    }
    let kept = unsafe { *value };
    let note = "unsafe { *value = 1 };";
    // unsafe { *value = 1 };
    let _ = (kept, note);
}
