#[derive(PartialEq, Eq, Ord)]
pub struct Canonical(u8);

impl PartialOrd for Canonical {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

#[derive(PartialEq)]
pub struct Partial(f32);

impl PartialOrd for Partial {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        self.0.partial_cmp(&other.0)
    }
}

pub fn text() -> &'static str {
    // Some(self.0.cmp(&other.0))
    "Some(self.0.cmp(&other.0))"
}

#[derive(PartialEq, Eq, Ord)]
pub struct Level(u8);

impl PartialOrd for Level {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        self.cmp(other).into()
    }
}
