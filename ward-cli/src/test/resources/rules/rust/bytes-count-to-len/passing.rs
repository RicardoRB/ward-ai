pub fn of_str(s: &str) -> usize {
    s.len()
}

pub fn chars_are_not_bytes(s: &str) -> usize {
    s.chars().count()
}

pub fn filtered(s: &str) -> usize {
    s.bytes().filter(|b| *b == b'a').count()
}

pub fn over_a_slice(v: &[u8]) -> usize {
    v.iter().count()
}

pub struct Buffer {
    data: Vec<u8>,
}

impl Buffer {
    pub fn bytes(&self) -> std::slice::Iter<'_, u8> {
        self.data.iter()
    }

    pub fn size(&self) -> usize {
        self.bytes().count()
    }
}

pub fn unknown_receiver<T: Source>(t: T) -> usize {
    t.bytes().count()
}

pub trait Source {
    fn bytes(&self) -> std::vec::IntoIter<u8>;
}
