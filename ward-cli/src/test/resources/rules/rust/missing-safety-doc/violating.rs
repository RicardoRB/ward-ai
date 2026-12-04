pub unsafe fn first() {}

/// Documented.
pub unsafe fn second() {}

/// Documented.
///
/// # safety
pub unsafe fn third() {}

/// Documented.
///
/// # Safety:
pub unsafe fn fourth() {}

pub unsafe trait Marker {}

pub struct Holder;

impl Holder {
    pub unsafe fn fifth(&self) {}
}

pub trait Raw {
    unsafe fn sixth(&self);
}

pub unsafe extern "C" fn seventh() {}
