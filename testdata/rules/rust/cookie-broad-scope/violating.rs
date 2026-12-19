fn broad() -> Cookie<'static> {
    Cookie::build(("session", "abc")).domain(".example.com").secure(true).build()
}

fn later(cookie: &mut Cookie<'static>) {
    cookie.set_domain(".example.com");
}
