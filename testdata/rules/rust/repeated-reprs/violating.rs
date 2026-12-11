#[repr(C, C)]
pub struct A(u8);

#[repr(u8, u8)]
pub enum B {
    X,
}
