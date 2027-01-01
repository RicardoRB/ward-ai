pub struct Counter {
    pub total: u32,
}

impl Counter {
    pub fn add(&mut self, value: u32) {
        self.total += value;
    }

    pub fn new() -> Self {
        Self { total: 0 }
    }

    pub fn show(&self) -> String {
        format!("{}", self.total)
    }

    pub fn later(&self) {
        todo!()
    }
}

pub trait Limit {
    fn limit(&self) -> u32;
    fn fixed(&self) -> u32 {
        1
    }
}

impl Limit for Counter {
    fn limit(&self) -> u32 {
        100
    }
}

pub fn text() -> &'static str {
    // fn f(&self) -> u32 { 1 }
    "fn f(&self) -> u32 { 1 }"
}

pub struct Guard;

impl Guard {
    pub fn keep(&mut self) {
        // no-op
    }

    pub(crate) fn prepare(self, _start: Option<u64>) -> Option<u64> {
        None
    }

    pub(super) fn trace(&self, core: Box<Core>) -> Box<Core> {
        core
    }
}

pub struct Builder<'a> {
    name: Option<&'a str>,
}

impl<'a> Builder<'a> {
    pub fn name(&self, name: &'a str) -> Self {
        Self { name: Some(name) }
    }
}

pub struct Biased;
pub struct Rotating {
    next: u32,
}

impl Biased {
    pub fn skip(&mut self) -> u32 {
        0
    }
}

impl Rotating {
    pub fn skip(&mut self) -> u32 {
        self.next += 1;
        self.next
    }
}

pub struct Shards;

impl Shards {
    #[cfg(not(loom))]
    fn index(&self) -> usize {
        random()
    }

    #[cfg(loom)]
    fn index(&self) -> usize {
        self.next()
    }
}
