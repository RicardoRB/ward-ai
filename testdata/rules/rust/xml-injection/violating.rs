fn write(writer: &mut Writer<Vec<u8>>) {
    let name = std::env::args().nth(1).unwrap();
    writer.write_event(Event::Text(BytesText::from_escaped(name))).unwrap();
    let tag = std::env::var("TAG").unwrap();
    let start = BytesStart::from_content(tag, 3);
    let _ = start;
}

fn read() {
    let user = std::env::args().nth(2).unwrap();
    let text = format!("<user name='{}'/>", user);
    let _ = roxmltree::Document::parse(&text);
}
