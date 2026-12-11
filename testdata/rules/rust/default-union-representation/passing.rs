#[repr(C)]
pub union Bits {
    pub int: u32,
    pub float: f32,
}

// union Bits { int: u32 }
pub fn described() -> &'static str {
    "union Bits { int: u32 }"
}
