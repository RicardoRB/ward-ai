use std::mem::transmute;

fn text(raw: &[u8]) -> &str {
    unsafe { transmute::<&[u8], &str>(raw) }
}
