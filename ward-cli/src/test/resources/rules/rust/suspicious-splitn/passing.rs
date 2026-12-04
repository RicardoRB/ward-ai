pub fn splits_in_two(s: &str) -> Option<&str> {
    s.splitn(2, ',').nth(1)
}

pub fn splits_from_the_right(s: &str) -> Option<&str> {
    s.rsplitn(2, '.').next()
}

pub fn plain_split(s: &str) -> usize {
    s.split(',').count()
}

pub fn count_is_a_constant(s: &str, limit: usize) -> usize {
    s.splitn(limit, ',').count()
}

pub struct Chunks {
    pieces: Vec<u8>,
}

impl Chunks {
    pub fn splitn(&self, count: usize, byte: u8) -> usize {
        self.pieces.len() + count + usize::from(byte)
    }

    pub fn run(&self) -> usize {
        self.splitn(1, 0)
    }
}

pub fn unknown_receiver<T: Splitter>(t: T) -> usize {
    t.splitn(1, ',')
}

pub trait Splitter {
    fn splitn(&self, count: usize, separator: char) -> usize;
}
