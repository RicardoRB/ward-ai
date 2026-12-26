use axum::extract::Path;

async fn configure(Path(id): Path<u32>) {
    unsafe { std::env::set_var("LEVEL", id.to_string()) };
}
