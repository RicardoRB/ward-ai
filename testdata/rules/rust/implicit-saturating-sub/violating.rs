pub fn drop_one(mut i: u32) -> u32 {
    if i != 0 {
        i -= 1;
    }
    if i > 0 {
        i -= 1;
    }
    i
}
