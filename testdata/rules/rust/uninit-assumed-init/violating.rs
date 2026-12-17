use std::mem::MaybeUninit;

fn make() -> u32 {
    unsafe { MaybeUninit::uninit().assume_init() }
}
