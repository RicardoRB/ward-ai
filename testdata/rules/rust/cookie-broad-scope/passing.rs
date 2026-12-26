fn host_only() -> Cookie<'static> {
    Cookie::build(("session", "abc")).domain("app.example.com").build()
}

fn from_config(host: &str) -> Cookie<'static> {
    Cookie::build(("session", "abc")).domain(host.to_owned()).build()
}

fn other_builder(mut site: SiteBuilder) {
    site.domain(".example.com");
}

fn host_only_later(cookie: &mut Cookie<'static>) {
    cookie.set_domain("app.example.com");
}

// Cookie::build(("a", "b")).domain(".example.com")
const NOTE: &str = "Cookie::build((\"a\", \"b\")).domain(\".example.com\")";
