use std::ffi::c_void;
unsafe fn restore(data: *mut c_void) -> Box<u32> {
    let kept = Box::from_raw(data as *mut u32);
    let note = "Box::from_raw(data as *mut c_void)";
    // Box::from_raw(data as *mut c_void)
    let _ = note;
    kept
}
