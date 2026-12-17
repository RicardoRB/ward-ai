fn checks(mut items: Vec<u32>, mut stream: impl Iterator<Item = u32>) {
    debug_assert!(items.pop().is_some());
    debug_assert_eq!(stream.next(), Some(1));
    debug_assert!(refill(&mut items));
}
