pub fn first_big(items: Vec<u32>) -> Option<u32> {
    items.into_iter().find(|item| *item > 10)
}

pub fn doubled(items: Vec<u32>) -> Option<u32> {
    for item in items {
        if item > 10 {
            return Some(item * 2);
        }
    }
    None
}

pub fn or_default(items: Vec<u32>) -> Option<u32> {
    for item in items {
        if item > 10 {
            return Some(item);
        }
    }
    Some(0)
}

pub fn text() -> &'static str {
    // for x in v { if c { return Some(x); } } None
    "for x in v { if c { return Some(x); } } None"
}
