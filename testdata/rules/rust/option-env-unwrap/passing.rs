fn version() -> &'static str {
    env!("APP_VERSION")
}

fn maybe() -> Option<&'static str> {
    option_env!("APP_VERSION")
}

fn fallback() -> &'static str {
    option_env!("APP_VERSION").unwrap_or("dev")
}

fn text() -> &'static str {
    "option_env!(\"A\").unwrap()"
}
// option_env!("A").unwrap()
