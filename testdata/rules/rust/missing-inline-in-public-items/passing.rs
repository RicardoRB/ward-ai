#[inline]
pub fn open(path: &str) -> usize {
    path.len()
}

fn private(path: &str) -> usize {
    path.len()
}

pub fn generic<T>(value: T) -> T {
    value
}

pub fn main() {}

pub struct Reader;

impl Reader {
    #[inline]
    pub fn read(&self) -> usize {
        0
    }

    fn hidden(&self) -> usize {
        1
    }
}

impl Default for Reader {
    fn default() -> Self {
        Reader
    }
}

fn text() -> &'static str {
    // pub fn read(&self) -> usize
    "pub fn read(&self) -> usize"
}
