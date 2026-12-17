use std::collections::HashMap;

unsafe fn convert(v: Vec<u8>, m: HashMap<u8, u8>) {
    let _ = std::mem::transmute::<Vec<u8>, Vec<i8>>(v);
    let _ = std::mem::transmute::<HashMap<u8, u8>, HashMap<i8, i8>>(m);
}
