struct Builder;

impl Builder {
    fn new() -> Self {
        Builder
    }

    fn make() -> Vec<u8> {
        Vec::new()
    }
}

struct Pool;

impl Pool {
    pub fn new(size: usize) -> Option<Pool> {
        (size > 0).then_some(Pool)
    }

    pub fn load(&self) -> usize {
        1
    }
}

struct Wrapper;

impl Wrapper {
    pub fn new(&self) -> usize {
        1
    }
}

fn show() -> &'static str {
    // fn new() -> Config
    "fn new() -> Config"
}

struct Shared {
    size: usize,
}

impl Shared {
    fn new() -> &'static Shared {
        static ONLY: Shared = Shared { size: 1 };
        &ONLY
    }
}
