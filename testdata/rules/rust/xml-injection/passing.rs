fn write(writer: &mut Writer<Vec<u8>>) {
    let name = std::env::args().nth(1).unwrap();
    writer.write_event(Event::Text(BytesText::new(&name))).unwrap();
    writer.write_event(Event::Text(BytesText::from_escaped("<b/>"))).unwrap();
    let escaped = quick_xml::escape::escape(&name).to_string();
    writer.write_event(Event::Text(BytesText::from_escaped(escaped))).unwrap();
}

fn read() {
    let count: u32 = std::env::args().nth(2).unwrap().parse().unwrap();
    let text = format!("<user id='{}'/>", count);
    let _ = roxmltree::Document::parse(&text);
    let fixed = "<user/>";
    let _ = roxmltree::Document::parse(fixed);
}
