use std::mem::transmute;
use std::num::NonZeroU32;

fn nonzero(raw: u32) -> NonZeroU32 {
    unsafe { transmute::<u32, NonZeroU32>(raw) }
}
