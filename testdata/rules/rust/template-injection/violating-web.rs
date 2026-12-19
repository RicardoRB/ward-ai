use axum::extract::Json;

async fn render(tera: &mut Tera, Json(body): Json<Page>) {
    tera.add_raw_template("page", &body.template).unwrap();
}
