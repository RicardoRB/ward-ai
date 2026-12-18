use axum::extract::Query;

async fn run(engine: &Engine, Query(params): Query<Script>) {
    let result: i64 = engine.eval(&params.code).unwrap();
}
