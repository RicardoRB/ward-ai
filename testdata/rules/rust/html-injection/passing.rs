use axum::response::Html;

fn fixed() -> Html<&'static str> {
    Html("<h1>Hello</h1>")
}

fn escaped() -> Html<String> {
    let name = std::env::args().nth(1).unwrap();
    let safe = html_escape::encode_text(&name).to_string();
    Html(format!("<h1>Hello {}</h1>", safe))
}

fn cleaned() -> Html<String> {
    let note = std::env::var("NOTE").unwrap();
    Html(ammonia::clean(&note))
}

fn number() -> Html<String> {
    let count: u32 = std::env::args().nth(1).unwrap().parse().unwrap();
    Html(format!("<p>{}</p>", count))
}

fn other(page: &Page) {
    let name = std::env::args().nth(1).unwrap();
    page.render(name);
}
