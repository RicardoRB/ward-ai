pub struct Marker;

pub unsafe fn step(pointer: *const ()) -> *const () {
    unsafe { pointer.add(1) }
}

pub unsafe fn mark(pointer: *mut Marker) -> *mut Marker {
    unsafe { pointer.offset(2) }
}

pub unsafe fn empty(pointer: *const [u8; 0]) -> *const [u8; 0] {
    unsafe { pointer.wrapping_add(3) }
}
