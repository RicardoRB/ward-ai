#[non_exhaustive]
pub struct Settings {
    pub width: u32,
}

pub struct Hidden {
    pub width: u32,
    height: u32,
}

struct Local {
    width: u32,
}

pub struct Tuple(pub u8, u8);

// pub struct Commented { pub width: u32 }
pub const TEXT: &str = "pub struct Quoted { pub width: u32 }";
