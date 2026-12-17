fn copy(src: &[u32], dst: &mut [u32], n: usize) {
    for i in 0..n {
        dst[i] = src[i] + 1;
    }
    for i in 0..n {
        dst[i] = src[n - i];
    }
    for i in 0..n {
        dst[i] = src[i];
        println!("{}", dst[i]);
    }
    let note = "for i in 0..n { dst[i] = src[i]; }";
    // for i in 0..n { dst[i] = src[i]; }
    let _ = note;
    dst[..n].copy_from_slice(&src[..n]);
}
