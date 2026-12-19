use axum::extract::Path;

async fn render(tera: &mut Tera, Path(id): Path<u32>) {
    tera.add_raw_template("page", "<p>fixed</p>").unwrap();
    let _ = id;
}
