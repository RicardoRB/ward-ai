pub fn signed(wide: u32, count: usize) -> (i32, isize) {
    let flipped = wide as i32;
    let size = count as isize;
    (flipped, size)
}
