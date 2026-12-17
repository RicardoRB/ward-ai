use std::mem::MaybeUninit;

fn make() -> u32 {
    let mut slot = MaybeUninit::<u32>::uninit();
    slot.write(1);
    unsafe { slot.assume_init() }
}

fn text() -> &'static str {
    "MaybeUninit::uninit().assume_init()"
}
// MaybeUninit::uninit().assume_init()
