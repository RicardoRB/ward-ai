fn run(engine: &Engine) {
    let script = std::env::args().nth(1).unwrap();
    let result: i64 = engine.eval(&script).unwrap();
}
