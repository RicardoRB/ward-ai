#[repr(C)]
pub union First {
    a: u32,
    b: f32,
}

#[repr(C, packed)]
pub union Second {
    a: u32,
    b: f32,
}

pub union Single {
    a: u32,
}
