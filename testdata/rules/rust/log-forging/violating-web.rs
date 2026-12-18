use actix_web::web;

async fn login(form: web::Form<Login>) {
    log::info!("login by {}", form.user);
}
