use axum::extract::Query;
use axum::response::Redirect;

async fn go(Query(params): Query<Next>) -> Redirect {
    let _ = params;
    Redirect::to("/home")
}
