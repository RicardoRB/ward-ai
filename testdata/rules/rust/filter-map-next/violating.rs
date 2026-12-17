fn first_number(items: &[&str]) -> Option<u32> {
    items.iter().filter_map(|s| s.parse().ok()).next()
}

fn first_even(items: &[u32]) -> Option<u32> {
    items
        .iter()
        .filter_map(|x| if x % 2 == 0 { Some(*x) } else { None })
        .next()
}
