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

fn slots() {
    let cells: [MaybeUninit<u8>; 8] = unsafe { MaybeUninit::uninit().assume_init() };
    let pair: (MaybeUninit<u8>, std::mem::MaybeUninit<u16>) = unsafe { MaybeUninit::uninit().assume_init() };
}

fn table() -> [[MaybeUninit<u8>; 2]; 2] {
    unsafe { MaybeUninit::uninit().assume_init() }
}
