pub fn filled(count: usize) -> Vec<u8> {
    let mut buffer = Vec::with_capacity(count);
    buffer.resize(count, 0);
    buffer
}

pub fn emptied(mut buffer: Vec<u8>) -> Vec<u8> {
    unsafe {
        buffer.set_len(0);
    }
    buffer
}

pub fn text() -> &'static str {
    // let mut v = Vec::with_capacity(n); unsafe { v.set_len(n); }
    "let mut v = Vec::with_capacity(n); unsafe { v.set_len(n); }"
}
