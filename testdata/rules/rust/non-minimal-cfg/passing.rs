#[cfg(all(unix, target_pointer_width = "64"))]
pub fn both() {}

#[cfg(unix)]
pub fn single() {}

#[cfg(any(unix, windows))]
pub fn either() {}

// #[cfg(all(unix))]
pub fn described() -> &'static str {
    "#[cfg(all(unix))]"
}
