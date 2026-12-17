unsafe fn convert(v: Vec<u8>, a: [u8; 4]) {
    let _ = std::mem::transmute::<[u8; 4], u32>(a);
    let _ = std::mem::transmute::<Vec<u8>, usize>(v);
    let _ = v.into_iter().map(|b| b as i8).collect::<Vec<i8>>();
}

// transmute::<Vec<u8>, Vec<i8>> in a comment
const NOTE: &str = "transmute::<Vec<u8>, Vec<i8>>";
