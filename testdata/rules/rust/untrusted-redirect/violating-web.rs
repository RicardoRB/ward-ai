use axum::extract::Query;
use axum::response::Redirect;

async fn go(Query(params): Query<Next>) -> Redirect {
    Redirect::to(&params.next)
}
