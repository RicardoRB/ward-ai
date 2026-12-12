fn session() -> Cookie<'static> {
    Cookie::build(("session", "abc")).same_site(SameSite::Lax).build()
}

// Cookie::build(("session", "abc")).build()
const NOTE: &str = "Cookie::build((\"session\", \"abc\")).build()";
