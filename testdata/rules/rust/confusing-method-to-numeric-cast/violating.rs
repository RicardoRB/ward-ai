fn cast() -> usize {
    let a = f32::max as usize;
    let b = u32::min as u64;
    a + b as usize
}
