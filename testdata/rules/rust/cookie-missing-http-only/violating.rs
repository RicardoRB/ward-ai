fn session() -> Cookie<'static> {
    Cookie::build(("session", "abc")).secure(true).build()
}
