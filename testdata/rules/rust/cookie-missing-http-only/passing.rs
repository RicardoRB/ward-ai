fn session() -> Cookie<'static> {
    Cookie::build(("session", "abc")).secure(true).http_only(true).build()
}

// Cookie::build(("session", "abc")).build()
const NOTE: &str = "Cookie::build((\"session\", \"abc\")).build()";
