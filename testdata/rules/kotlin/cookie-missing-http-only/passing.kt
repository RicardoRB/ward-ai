package fixture

fun f(cookie: Cookie) {
    val a = ResponseCookie.from("a", "b").httpOnly(true).build()
    val b = Cookie(name = "n", value = "v", httpOnly = true)
    cookie.httpOnly = true
    sessionConfig.setUseHttpOnlyCookie(true)
    val httpOnly = false
    // cookie.httpOnly = false
    val text = "cookie.httpOnly = false"
}
