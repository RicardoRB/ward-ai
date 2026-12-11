fn second(items: &[u32]) -> Option<&u32> {
    items.iter().nth(1)
}

fn skipped(items: &[u32]) -> Vec<u32> {
    items.iter().skip(1).copied().collect()
}

fn text() -> &'static str {
    "it.skip(1).next()"
}
// it.skip(1).next()
