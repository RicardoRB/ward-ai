fn run(engine: &Engine) {
    let script = std::env::args().nth(1).unwrap();
    let _ = script.len();
    let result: i64 = engine.eval("40 + 2").unwrap();
}
