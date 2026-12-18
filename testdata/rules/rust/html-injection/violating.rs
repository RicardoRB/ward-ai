use axum::response::Html;

fn page() -> Html<String> {
    let name = std::env::args().nth(1).unwrap();
    let body = format!("<h1>Hello {}</h1>", name);
    Html(body)
}

fn raw(filters: Filters) {
    let note = std::env::var("NOTE").unwrap();
    askama::filters::Safe(note);
}
