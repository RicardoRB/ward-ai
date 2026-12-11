fn version() -> &'static str {
    option_env!("APP_VERSION").unwrap()
}

fn named() -> &'static str {
    option_env!("APP_NAME").expect("the build sets the name")
}
