fn configure() {
    let key = std::env::args().nth(1).unwrap();
    let value = std::env::args().nth(2).unwrap();
    unsafe { std::env::set_var(key, value) };
}
