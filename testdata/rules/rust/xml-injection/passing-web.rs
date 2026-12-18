use axum::extract::Path;

async fn write(writer: &mut Writer<Vec<u8>>, Path(id): Path<u32>) {
    writer.write_event(Event::Text(BytesText::new("fixed"))).unwrap();
    let _ = id;
}
