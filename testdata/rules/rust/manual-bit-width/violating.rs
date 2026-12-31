use std::mem::size_of;
fn bits() -> usize {
    size_of::<u32>() * 8
}
fn bits_again() -> usize {
    8 * std::mem::size_of::<u64>()
}

fn aliased() -> usize {
    std::mem::size_of::<UnsignedShort>() * 8
}
