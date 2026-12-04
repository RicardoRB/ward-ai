pub fn with_map_or(o: Option<i32>) -> i32 {
    o.map_or(0, |x| x + 1)
}

pub fn with_map_or_else(o: Option<i32>) -> i32 {
    o.map_or_else(|| 0, |x| x + 1)
}

pub fn plain_unwrap_or(o: Option<i32>) -> i32 {
    o.unwrap_or(0)
}

pub fn over_an_iterator(v: Vec<i32>) -> i32 {
    v.iter().map(|x| x + 1).next().unwrap_or(0)
}

pub struct Lazy {
    value: i32,
}

impl Lazy {
    pub fn map(&self, f: impl Fn(i32) -> i32) -> Lazy {
        Lazy { value: f(self.value) }
    }

    pub fn unwrap_or(&self, other: i32) -> i32 {
        self.value + other
    }

    pub fn run(&self) -> i32 {
        self.map(|x| x + 1).unwrap_or(0)
    }
}
