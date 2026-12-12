#[derive(PartialEq, Eq, PartialOrd, Ord)]
pub struct Both(u8);

#[derive(PartialEq, Eq)]
pub struct ByHand(u8);

impl PartialOrd for ByHand {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for ByHand {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.0.cmp(&other.0)
    }
}

pub fn text() -> &'static str {
    // #[derive(Ord)] impl PartialOrd for Second
    "#[derive(Ord)] impl PartialOrd for Second"
}
