use std::mem::transmute;

fn flag(raw: u8) -> (bool, u8) {
    let a = raw != 0;
    let b = unsafe { transmute::<bool, u8>(true) };
    let text = "transmute::<u8, bool>(raw)";
    // transmute::<u8, bool>(raw)
    let _ = text;
    (a, b)
}
