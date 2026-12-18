use actix_web::{web, HttpRequest};

async fn run(engine: &Engine, req: HttpRequest) {
    let text = req.query_string();
    let result: i64 = engine.eval_expression(text).unwrap();
}
