pub fn order(items: &mut Vec<(u8, u8)>) {
    items.sort_by_key(|item| {
        let _ = item.0;
    });
}

pub fn largest(items: &[u8]) -> Option<&u8> {
    items.iter().max_by_key(|item| {
        println!("{item}");
    })
}
