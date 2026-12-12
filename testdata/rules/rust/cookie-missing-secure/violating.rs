fn session() -> Cookie<'static> {
    Cookie::build(("session", "abc")).http_only(true).build()
}
