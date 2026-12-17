fn copy(src: &[u32], dst: &mut [u32], n: usize) {
    for i in 0..n {
        dst[i] = src[i];
    }
}
