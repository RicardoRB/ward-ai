pub struct Mixed {
    pub id: u32,
    name: String,
}

pub struct Scoped {
    pub id: u32,
    pub(crate) name: String,
}

pub struct Pair(pub u8, u8);
