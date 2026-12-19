use axum::body::Bytes;
use axum::extract::Form;

async fn write(writer: &mut Writer<Vec<u8>>, Form(form): Form<Entry>) {
    writer.write_event(Event::Text(BytesText::from_escaped(form.name))).unwrap();
}
