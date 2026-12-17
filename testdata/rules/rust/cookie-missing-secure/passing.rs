fn session() -> Cookie<'static> {
    Cookie::build(("session", "abc")).secure(true).http_only(true).build()
}

fn plain() -> Cookie<'static> {
    Cookie::new("a", "b")
}

// Cookie::build(("session", "abc")).build()
const NOTE: &str = "Cookie::build((\"session\", \"abc\")).build()";
