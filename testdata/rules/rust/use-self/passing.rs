struct Counter {
    value: u32,
}

impl Counter {
    fn new() -> Self {
        Self { value: 0 }
    }

    fn other() -> Other {
        Other { value: 0 }
    }
}

struct Other {
    value: u32,
}

// fn new() -> Counter in a comment
const NOTE: &str = "fn new() -> Counter { Counter { value: 0 } }";
