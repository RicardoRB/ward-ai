use axum::response::Redirect;

fn go() -> Redirect {
    let _next = std::env::var("NEXT").unwrap();
    Redirect::to("/home")
}
