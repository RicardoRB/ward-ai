fn configure() {
    let value = std::env::args().nth(2).unwrap();
    let _ = value.len();
    unsafe { std::env::set_var("MODE", "fast") };
}
