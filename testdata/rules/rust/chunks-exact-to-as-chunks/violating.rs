const LANE: usize = 4;

pub fn words(bytes: &[u8]) -> usize {
    bytes.chunks_exact(4).count()
}

pub fn words_mut(bytes: &mut [u8]) {
    for chunk in bytes.chunks_exact_mut(8) {
        chunk[0] = 0;
    }
}

pub fn owned(bytes: Vec<u8>) -> usize {
    bytes.chunks_exact(2).count()
}

pub fn lanes(bytes: &[u8]) -> usize {
    bytes.chunks_exact(LANE).count()
}
