#[repr(C, packed)]
pub struct A(u8);

#[repr(u8)]
pub enum B {
    X,
}

// #[repr(C, C)]
pub const TEXT: &str = "#[repr(C, C)]";
