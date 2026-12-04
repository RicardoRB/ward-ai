#[cfg(any(unix))]
pub fn first() {}

#[cfg(all(unix))]
pub fn second() {}

#[cfg(all(unix, any(windows)))]
pub fn third() {}

#[cfg(all())]
pub fn fourth() {}
