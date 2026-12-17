fn first_big(items: &[u32]) -> Option<&u32> {
    items.iter().find(|x| **x >= 10)
}

fn after(items: &[u32]) -> Vec<u32> {
    items.iter().skip_while(|x| **x < 10).copied().collect()
}

fn text() -> &'static str {
    "it.skip_while(f).next()"
}
// it.skip_while(f).next()
