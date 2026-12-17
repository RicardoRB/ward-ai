use std::mem::transmute;
use std::num::NonZeroU32;

fn nonzero(raw: u32) -> (Option<NonZeroU32>, u32) {
    let a = NonZeroU32::new(raw);
    let b = unsafe { transmute::<NonZeroU32, u32>(NonZeroU32::MIN) };
    let c = unsafe { transmute::<u32, f32>(raw) };
    let text = "transmute::<u32, NonZeroU32>(raw)";
    // transmute::<u32, NonZeroU32>(raw)
    let _ = (text, c);
    (a, b)
}
