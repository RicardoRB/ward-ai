use std::mem;

unsafe fn swap_out(slot: &mut u32, other: &mut String) -> u32 {
    let old = mem::replace(slot, mem::zeroed());
    let _ = std::mem::replace(other, std::mem::uninitialized());
    old
}

unsafe fn swap_maybe(slot: &mut u32) -> u32 {
    mem::replace(slot, std::mem::MaybeUninit::uninit().assume_init())
}
