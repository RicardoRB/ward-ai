use actix_web::{web, HttpRequest};

async fn run(engine: &Engine, req: HttpRequest) {
    let result: i64 = engine.eval_expression("1 + 2").unwrap();
    let _ = req;
}
