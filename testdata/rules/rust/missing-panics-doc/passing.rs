/// Takes the first item.
///
/// # Panics
///
/// Panics when the slice is empty.
pub fn documented(items: &[u8]) -> u8 {
    *items.first().unwrap()
}

fn private(items: &[u8]) -> u8 {
    *items.first().unwrap()
}

pub fn safe(items: &[u8]) -> u8 {
    items.first().copied().unwrap_or(0)
}

pub fn debug_only(left: u8, right: u8) {
    debug_assert_eq!(left, right);
}

pub fn text() -> &'static str {
    // items.first().unwrap()
    "items.first().unwrap()"
}
