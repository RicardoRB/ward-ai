fn words(bytes: &[u8]) -> usize {
    bytes.chunks_exact(4).count()
}
fn words_mut(bytes: &mut [u8]) {
    for chunk in bytes.chunks_exact_mut(8) {
        chunk[0] = 0;
    }
}
