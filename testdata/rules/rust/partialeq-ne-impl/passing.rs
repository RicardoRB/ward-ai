struct Point {
    x: u32,
}

impl PartialEq for Point {
    fn eq(&self, other: &Self) -> bool {
        self.x == other.x
    }
}

impl Point {
    fn ne(&self, other: &Self) -> bool {
        self.x != other.x
    }
}

fn text() -> &'static str {
    "fn ne(&self, other: &Self) -> bool"
}
// fn ne(&self, other: &Self) -> bool
