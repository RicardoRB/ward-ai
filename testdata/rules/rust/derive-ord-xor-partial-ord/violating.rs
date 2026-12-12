#[derive(PartialEq, Eq, PartialOrd)]
pub struct First(u8);

impl Ord for First {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.0.cmp(&other.0)
    }
}

#[derive(PartialEq, Eq, Ord)]
pub struct Second(u8);

impl PartialOrd for Second {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
