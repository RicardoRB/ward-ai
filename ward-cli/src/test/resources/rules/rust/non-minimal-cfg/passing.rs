#[cfg(unix)]
pub fn first() {}

#[cfg(any(unix, windows))]
pub fn second() {}

#[cfg(all(unix, not(windows)))]
pub fn third() {}

#[cfg_attr(any(unix), derive(Debug))]
pub struct Fourth;
