use actix_web::web;

async fn login(id: web::Path<u32>) {
    log::info!("login by {}", id);
}
