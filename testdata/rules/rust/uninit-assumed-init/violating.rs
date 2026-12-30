use std::mem::MaybeUninit;

fn make() -> u32 {
    unsafe { MaybeUninit::uninit().assume_init() }
}

fn mixed() {
    let pair: (MaybeUninit<u8>, u32) = unsafe { MaybeUninit::uninit().assume_init() };
    let one: u32 = unsafe { MaybeUninit::uninit().assume_init() };
}

struct MaybeUninit<T>(T);

fn own_type() {
    let values: [MaybeUninit<u8>; 2] = unsafe { MaybeUninit::uninit().assume_init() };
}
