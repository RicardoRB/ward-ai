#[cfg(all(unix))]
pub fn only_unix() {}

#[cfg(any(feature = "x"))]
pub fn only_x() {}
