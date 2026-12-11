fn third(items: &[u32]) -> Option<&u32> {
    items.get(2)
}

fn first(items: &[u32]) -> Option<&u32> {
    items.iter().nth(0)
}

fn mapped(items: &[u32]) -> Option<u32> {
    items.iter().map(|x| x + 1).nth(2)
}

fn text() -> &'static str {
    "v.iter().nth(2)"
}
// v.iter().nth(2)
