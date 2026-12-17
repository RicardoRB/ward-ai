pub fn small() -> usize {
    let small = [0u8; 4096];
    small.len()
}

pub fn heap() -> usize {
    let heap = vec![0u8; 2_000_000];
    heap.len()
}

pub fn units() -> usize {
    let units = [(); 2_000_000];
    units.len()
}

pub static TABLE: [u8; 2_000_000] = [0; 2_000_000];

pub fn text() -> &'static str {
    // let big = [0u8; 2_000_000];
    "let big = [0u8; 2_000_000];"
}
