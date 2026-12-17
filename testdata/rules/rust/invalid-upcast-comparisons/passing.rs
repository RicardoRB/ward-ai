pub fn fine(x: u8) -> bool {
    x as u32 > 200
}

pub fn same(x: u32) -> bool {
    x as u64 > 300
}

pub fn unknown(x: Mystery) -> bool {
    x as u32 > 300
}
