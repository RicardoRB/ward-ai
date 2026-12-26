const NONE: usize = 0;

pub struct Frames;

impl Frames {
    pub fn chunks_exact(&self, size: usize) -> usize {
        size
    }
}

pub fn words(bytes: &[u8], size: usize) -> usize {
    let dynamic = bytes.chunks_exact(size).count();
    let note = "bytes.chunks_exact(4)";
    // bytes.chunks_exact(4)
    let _ = note;
    dynamic + bytes.chunks(4).count()
}

pub fn own(frames: &Frames) -> usize {
    frames.chunks_exact(4)
}

pub fn nothing(bytes: &[u8]) -> usize {
    bytes.chunks_exact(0).count() + bytes.chunks_exact(NONE).count()
}

pub fn already(bytes: &[u8]) -> usize {
    bytes.as_chunks::<4>().0.len()
}
