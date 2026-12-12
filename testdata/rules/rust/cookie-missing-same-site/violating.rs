fn session() -> Cookie<'static> {
    Cookie::build(("session", "abc")).secure(true).http_only(true).build()
}
