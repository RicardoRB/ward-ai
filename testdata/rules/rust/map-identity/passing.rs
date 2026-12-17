fn plus(items: &[u32]) -> Vec<u32> {
    items.iter().copied().map(|x| x + 1).collect()
}

fn swapped(items: &[(u32, u32)]) -> Vec<u32> {
    items.iter().map(|(a, b)| *b + *a).collect()
}

fn cloned(items: &[String]) -> Vec<String> {
    items.iter().map(Clone::clone).collect()
}

fn text() -> &'static str {
    "it.map(|x| x)"
}
// it.map(|x| x)
