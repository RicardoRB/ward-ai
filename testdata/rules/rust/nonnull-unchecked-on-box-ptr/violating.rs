use std::ptr::NonNull;

fn leak(value: Box<u32>) -> NonNull<u32> {
    unsafe { NonNull::new_unchecked(Box::into_raw(value)) }
}
