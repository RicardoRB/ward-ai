#[derive(Hash, PartialEq, Eq)]
pub struct Whole {
    id: u32,
}

pub struct Plain {
    id: u32,
}

impl PartialEq for Plain {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

pub fn text() -> &'static str {
    // #[derive(Hash)] impl PartialEq for Key
    "#[derive(Hash)] impl PartialEq for Key"
}
