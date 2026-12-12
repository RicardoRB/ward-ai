fn session() -> Cookie<'static> {
    Cookie::build(("session", "abc")).secure(false).http_only(false).build()
}
