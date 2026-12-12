pub struct Record {
    pub id: u32,
    name: String,
}

pub struct Wrapper(pub u32);

// pub(crate) id: u32
pub const TEXT: &str = "pub(crate) id: u32";
