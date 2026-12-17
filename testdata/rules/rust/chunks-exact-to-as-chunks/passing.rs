fn words(bytes: &[u8], size: usize) -> usize {
    let dynamic = bytes.chunks_exact(size).count();
    let note = "bytes.chunks_exact(4)";
    // bytes.chunks_exact(4)
    let _ = note;
    dynamic + bytes.chunks(4).count()
}
