use axum::extract::Path;
use axum::response::Html;

async fn page(Path(id): Path<u32>) -> Html<String> {
    let body = format!("<h1>Hello {}</h1>", id);
    Html(body)
}
