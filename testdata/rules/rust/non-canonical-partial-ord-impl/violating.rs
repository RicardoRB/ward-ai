#[derive(PartialEq, Eq, Ord)]
pub struct Rank(u8);

impl PartialOrd for Rank {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.0.cmp(&other.0))
    }
}

#[derive(PartialEq, Eq, Ord)]
pub struct Grade(u8);

impl PartialOrd for Grade {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        self.0.cmp(&other.0).into()
    }
}
