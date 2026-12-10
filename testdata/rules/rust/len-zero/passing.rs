pub fn empty(v: &[i32]) -> bool {
    v.is_empty()
}

pub struct Bag(Vec<i32>);

impl Bag {
    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

pub fn exact(it: impl ExactSizeIterator<Item = u8>) -> bool {
    it.len() > 0
}

pub fn range(r: std::ops::Range<usize>) -> bool {
    r.len() > 0
}

pub fn unknown(source: Source) -> bool {
    let found = source.load();
    found.len() == 0
}
