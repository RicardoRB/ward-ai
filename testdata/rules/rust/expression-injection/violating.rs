fn run(engine: &Engine) {
    let text = std::env::args().nth(1).unwrap();
    let result: i64 = engine.eval_expression(&text).unwrap();
}
