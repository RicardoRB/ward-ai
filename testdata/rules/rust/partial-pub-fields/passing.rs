pub struct AllPublic {
    pub id: u32,
    pub name: String,
}

pub struct NonePublic {
    id: u32,
    name: String,
}

pub struct Empty;

// pub struct Commented { pub id: u32, name: String }
pub const TEXT: &str = "pub struct Quoted { pub id: u32, name: String }";
