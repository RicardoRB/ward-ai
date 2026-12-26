use axum::extract::Path;

async fn run(engine: &Engine, Path(id): Path<u32>) {
    let script = format!("{}", id);
    let result: i64 = engine.eval(&script).unwrap();
}
