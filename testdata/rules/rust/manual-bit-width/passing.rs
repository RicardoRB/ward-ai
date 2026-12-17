use std::mem::size_of;
fn bits() -> usize {
    let bytes = size_of::<u32>() * 4;
    let width = u32::BITS as usize;
    let note = "size_of::<u32>() * 8";
    // size_of::<u32>() * 8
    let _ = note;
    bytes + width
}
