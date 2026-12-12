pub fn empty() -> Vec<u32> {
    Vec::new()
}

pub fn sized() -> Vec<u32> {
    Vec::with_capacity(8)
}

// Vec::with_capacity(0)
pub fn described() -> &'static str {
    "Vec::with_capacity(0)"
}

pub struct Pool(Vec<u8>);

impl Pool {
    pub fn with_capacity(size: usize) -> Pool {
        Pool(Vec::with_capacity(size))
    }

    pub fn empty() -> Pool {
        Pool::with_capacity(0)
    }
}
