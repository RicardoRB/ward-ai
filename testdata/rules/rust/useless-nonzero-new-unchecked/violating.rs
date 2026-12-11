use std::num::NonZeroU32;

fn five() -> NonZeroU32 {
    unsafe { NonZeroU32::new_unchecked(5) }
}
