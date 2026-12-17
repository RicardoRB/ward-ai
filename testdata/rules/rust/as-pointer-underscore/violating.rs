fn pointer(x: &u32) -> *const u32 {
    x as *const _
}

fn pointer_mut(x: &mut u32) -> *mut u32 {
    x as *mut _
}
