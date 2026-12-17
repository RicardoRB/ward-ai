use std::mem::transmute;

fn text(raw: &[u8]) -> (&str, &[u8]) {
    let a = std::str::from_utf8(raw).unwrap_or("");
    let b = unsafe { transmute::<&str, &[u8]>(a) };
    let c = unsafe { transmute::<&[u8], &[u16]>(raw) };
    let literal = "transmute::<&[u8], &str>(raw)";
    // transmute::<&[u8], &str>(raw)
    let _ = (literal, c);
    (a, b)
}
