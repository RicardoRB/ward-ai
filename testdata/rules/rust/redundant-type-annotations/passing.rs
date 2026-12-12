fn build() {
    let text = String::from("a");
    let names: Vec<String> = Vec::new();
    let count: u64 = u32::from(3u8).into();
    let other: Box<str> = Box::from("a");
    let note = "let text: String = String::from(a);";
    // let text: String = String::from("a");
    let _ = (text, names, count, other, note);
}
