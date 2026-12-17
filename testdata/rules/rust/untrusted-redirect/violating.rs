use axum::response::Redirect;

fn go() -> Redirect {
    let next = std::env::var("NEXT").unwrap();
    Redirect::to(&next)
}
