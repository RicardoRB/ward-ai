#[cfg(test)]
mod tests {}

#[cfg(not(feature = "std"))]
fn fallback() {}

#[cfg(all(unix, not(target_os = "macos")))]
fn unix_only() {}

#[cfg(not(debug_assertions))]
fn release_only() {}

fn text() -> &'static str {
    "#[cfg(not(test))]"
}
// #[cfg(not(test))]
