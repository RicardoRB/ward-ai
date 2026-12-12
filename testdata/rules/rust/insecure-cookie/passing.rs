fn session() -> Cookie<'static> {
    Cookie::build(("session", "abc")).secure(true).http_only(true).build()
}

// Cookie::build(("a", "b")).secure(false)
const NOTE: &str = "Cookie::build((\"a\", \"b\")).secure(false)";
