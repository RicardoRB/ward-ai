fn first_number(items: &[&str]) -> Option<u32> {
    items.iter().find_map(|s| s.parse().ok())
}

fn all(items: &[&str]) -> Vec<u32> {
    items.iter().filter_map(|s| s.parse().ok()).collect()
}

fn text() -> &'static str {
    "it.filter_map(f).next()"
}
// it.filter_map(f).next()
