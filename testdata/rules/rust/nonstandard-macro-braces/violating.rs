fn build() {
    let items = vec!{1, 2, 3};
    println![ "{}", items.len() ];
    let text = format!{"{}", items.len()};
    assert_eq!{text.len(), 1};
}
