struct Point {
    x: u32,
}

impl PartialEq for Point {
    fn eq(&self, other: &Self) -> bool {
        self.x == other.x
    }

    fn ne(&self, other: &Self) -> bool {
        self.x != other.x
    }
}
