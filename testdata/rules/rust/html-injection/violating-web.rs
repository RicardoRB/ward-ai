use axum::extract::Query;
use axum::response::Html;

async fn page(Query(params): Query<Greeting>) -> Html<String> {
    let body = format!("<h1>Hello {}</h1>", params.name);
    Html(body)
}
