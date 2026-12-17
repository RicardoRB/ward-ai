#[inline]
#[must_use]
pub fn once() -> u32 {
    1
}

// #[inline] #[inline]
pub fn described() -> &'static str {
    "#[inline] #[inline]"
}
