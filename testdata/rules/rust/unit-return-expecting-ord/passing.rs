pub fn order(items: &mut Vec<(u8, u8)>) {
    items.sort_by_key(|item| item.0);
    items.sort_by_key(|item| {
        let _ = item.1;
        item.0
    });
}

pub fn text() -> &'static str {
    // v.sort_by_key(|x| { foo(x); })
    "v.sort_by_key(|x| { foo(x); })"
}
