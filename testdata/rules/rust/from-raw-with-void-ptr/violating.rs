use std::ffi::c_void;
unsafe fn restore(data: *mut u32) -> Box<u32> {
    Box::from_raw(data as *mut c_void)
}
