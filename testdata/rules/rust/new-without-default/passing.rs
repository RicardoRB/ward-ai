#[derive(Default)]
pub struct Derived {
    count: u32,
}

impl Derived {
    pub fn new() -> Self {
        Derived { count: 0 }
    }
}

pub struct ByHand {
    count: u32,
}

impl ByHand {
    pub fn new() -> Self {
        ByHand { count: 0 }
    }
}

impl Default for ByHand {
    fn default() -> Self {
        Self::new()
    }
}

pub struct Other {
    count: u32,
}

impl Other {
    pub fn new(count: u32) -> Self {
        Other { count }
    }

    pub fn maybe() -> Option<Self> {
        None
    }

    fn private() -> Self {
        Other { count: 0 }
    }
}

pub fn text() -> &'static str {
    // pub fn new() -> Self
    "pub fn new() -> Self"
}
