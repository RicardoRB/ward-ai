use axum::extract::Form;

async fn configure(Form(form): Form<Setting>) {
    unsafe { std::env::set_var(form.key, form.value) };
}
