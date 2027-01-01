pub fn show(items: Vec<u32>) {
    for item in items {
        println!("{item}");
    }
}

pub fn paired(items: Vec<u32>) {
    let mut iter = items.into_iter();
    while let Some(first) = iter.next() {
        let second = iter.next();
        println!("{first} {second:?}");
    }
}

// while let Some(item) = iter.next() { go(item); }
pub fn described() -> &'static str {
    "while let Some(item) = iter.next() { go(item); }"
}

pub fn grouped(items: Vec<u32>) {
    let mut iter = items.into_iter().peekable();
    while let Some(item) = iter.next() {
        if iter.peek() == Some(&item) {
            continue;
        }
        println!("{item}");
    }
}

pub struct Walker {
    pending: std::vec::IntoIter<u32>,
    seen: Vec<u32>,
}

impl Walker {
    pub fn drain(&mut self) {
        while let Some(item) = self.pending.next() {
            self.record(item);
        }
    }

    fn record(&mut self, item: u32) {
        self.seen.push(item);
    }
}

fn chunks(bytes: &[u8]) -> usize {
    let mut it = bytes.chunks_exact(3);
    while let Some(chunk) = it.next() {
        record(chunk);
    }
    it.remainder().len()
}
