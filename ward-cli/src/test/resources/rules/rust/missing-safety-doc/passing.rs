/// Documented.
///
/// # Safety
///
/// The caller must hold.
pub unsafe fn first() {}

/// Documented.
///
/// ## Safety
pub unsafe fn second() {}

/// Documented.
///
/// # SAFETY
pub unsafe fn third() {}

unsafe fn fourth() {}

#[doc(hidden)]
pub unsafe fn fifth() {}

pub fn sixth() {}

/// Documented.
///
/// # Safety
pub unsafe trait Marker {}
