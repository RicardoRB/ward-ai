use std::num::NonZeroU32;

fn five() -> NonZeroU32 {
    const { NonZeroU32::new(5).unwrap() }
}

fn runtime(value: u32) -> NonZeroU32 {
    unsafe { NonZeroU32::new_unchecked(value) }
}

fn text() -> &'static str {
    "NonZeroU32::new_unchecked(5)"
}
// NonZeroU32::new_unchecked(5)
