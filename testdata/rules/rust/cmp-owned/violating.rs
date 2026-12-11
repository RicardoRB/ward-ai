fn same(text: &str) -> bool {
    text == "a".to_string() || "b".to_owned() != text || text == String::from("c")
}
