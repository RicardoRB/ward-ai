pub fn check(items: Vec<u8>, text: String, other: Other) {
    assert!(items.is_empty(), "left over");
    assert_eq!(text, "");
    assert!(other.is_empty());
}
