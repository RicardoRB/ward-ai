#[repr(C)]
#[repr(C)]
pub struct Twice {
    pub a: i32,
}

#[repr(C, C)]
pub struct Inside {
    pub a: i32,
}
