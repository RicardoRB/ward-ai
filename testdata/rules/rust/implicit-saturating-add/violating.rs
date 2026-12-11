pub fn bump(mut i: u32) -> u32 {
    if i != u32::MAX {
        i += 1;
    }
    i
}
