pub fn literal_index() -> i32 {
    let a = [1, 2, 3];
    a[3]
}

pub fn typed_index(b: [u8; 4]) -> u8 {
    b[10]
}

pub fn repeated() -> u8 {
    let c = [0u8; 8];
    c[8]
}

pub fn reference(d: &[u8; 2]) -> u8 {
    d[2]
}

pub fn ranges() -> usize {
    let e: [u8; 3] = [1, 2, 3];
    let x = &e[1..5];
    let y = &e[4..];
    let z = &e[..=3];
    x.len() + y.len() + z.len()
}
