fn run(engine: &Engine) {
    let text = std::env::args().nth(1).unwrap();
    let _ = text.len();
    let result: i64 = engine.eval_expression("40 + 2").unwrap();
}
