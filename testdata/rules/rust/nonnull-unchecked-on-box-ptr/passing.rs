use std::ptr::NonNull;

fn leak(value: Box<u32>) -> NonNull<u32> {
    NonNull::from(Box::leak(value))
}

fn raw(pointer: *mut u32) -> NonNull<u32> {
    unsafe { NonNull::new_unchecked(pointer) }
}

// NonNull::new_unchecked(Box::into_raw(value)) in a comment
const NOTE: &str = "NonNull::new_unchecked(Box::into_raw(value))";
