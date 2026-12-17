use std::mem::transmute;

fn flag(raw: u8) -> bool {
    unsafe { transmute::<u8, bool>(raw) }
}
