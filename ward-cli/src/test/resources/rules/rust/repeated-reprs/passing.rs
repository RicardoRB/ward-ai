#[repr(C)]
pub struct Once {
    pub a: i32,
}

#[repr(C)]
#[repr(packed)]
pub struct Mixed {
    pub a: i32,
}
