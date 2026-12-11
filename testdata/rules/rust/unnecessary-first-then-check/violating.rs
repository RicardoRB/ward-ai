fn has_any(items: &[u32]) -> bool {
    items.first().is_some()
}

fn has_none(items: &[u32]) -> bool {
    items.last().is_none()
}
