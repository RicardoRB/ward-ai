fn has_any(items: &[u32]) -> bool {
    !items.is_empty()
}

fn value(items: &[u32]) -> Option<u32> {
    items.first().copied()
}

fn matches(items: &[u32]) -> bool {
    items.first().is_some_and(|x| *x > 1)
}

fn text() -> &'static str {
    "v.first().is_some()"
}
// v.first().is_some()
