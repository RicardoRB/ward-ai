fn checks(mut items: Vec<u32>, stream: impl Iterator<Item = u32>) {
    let popped = items.pop();
    debug_assert!(popped.is_some());
    debug_assert!(items.is_empty());
    debug_assert_eq!(items.len(), 0);
    assert!(items.pop().is_none());
    let text = "debug_assert!(items.pop().is_some())";
    // debug_assert!(items.pop().is_some());
    let _ = (text, stream);
}

struct Entry {
    next: Option<u32>,
    prev: Option<u32>,
}

fn fields(entry: &Entry) {
    debug_assert!(entry.next.is_none());
    debug_assert_eq!(entry.prev, None);
}
